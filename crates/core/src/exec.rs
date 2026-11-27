//! Allow-listed, shell-free process execution.
//!
//! Security properties:
//! * Only programs in the [`Tool`] enum can be executed.
//! * Programs are resolved from a fixed list of system directories, never from
//!   `$PATH`, so a writable directory early in `$PATH` cannot hijack them.
//! * Arguments are passed as an argument vector. No shell is ever involved, so
//!   metacharacters in arguments have no special meaning.
//! * The child environment is cleared and replaced with a minimal, fixed one
//!   (`LC_ALL=C` so output parsing is locale independent).
//! * Every invocation has a timeout and an output size limit.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::error::{CoreError, CoreResult};

/// Directories searched for system tools, in order.
pub const SYSTEM_BIN_DIRS: &[&str] = &["/usr/bin", "/usr/sbin", "/bin", "/sbin"];

/// Maximum bytes captured from stdout or stderr.
pub const MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

/// The complete set of external programs this application may run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tool {
    Ip,
    Ping,
    Traceroute,
    Mtr,
    Nft,
    Wg,
    WgQuick,
    Resolvectl,
    Pkexec,
    Unshare,
    Resolvconf,
    /// coreutils `install`, only ever run through pkexec to install the helper.
    Install,
    /// coreutils `rm`, only run through pkexec to remove the app-installed helper.
    Rm,
    /// Debian package manager (query, or removal of this app through pkexec).
    Dpkg,
    /// RPM package manager (query, or removal of this app through pkexec).
    Rpm,
}

impl Tool {
    /// All runtime dependencies, for dependency checks (`Install` is coreutils).
    pub const ALL: [Tool; 11] = [
        Tool::Ip,
        Tool::Ping,
        Tool::Traceroute,
        Tool::Mtr,
        Tool::Nft,
        Tool::Wg,
        Tool::WgQuick,
        Tool::Resolvectl,
        Tool::Pkexec,
        Tool::Unshare,
        Tool::Resolvconf,
    ];

    /// Executable file name.
    pub fn binary(self) -> &'static str {
        match self {
            Tool::Ip => "ip",
            Tool::Ping => "ping",
            Tool::Traceroute => "traceroute",
            Tool::Mtr => "mtr",
            Tool::Nft => "nft",
            Tool::Wg => "wg",
            Tool::WgQuick => "wg-quick",
            Tool::Resolvectl => "resolvectl",
            Tool::Pkexec => "pkexec",
            Tool::Unshare => "unshare",
            Tool::Resolvconf => "resolvconf",
            Tool::Install => "install",
            Tool::Rm => "rm",
            Tool::Dpkg => "dpkg",
            Tool::Rpm => "rpm",
        }
    }

    /// Arch Linux package that provides the tool (see [`crate::distro`] for other distributions).
    pub fn arch_package(self) -> &'static str {
        match self {
            Tool::Ip => "iproute2",
            Tool::Ping => "iputils",
            Tool::Traceroute => "traceroute",
            Tool::Mtr => "mtr",
            Tool::Nft => "nftables",
            Tool::Wg | Tool::WgQuick => "wireguard-tools",
            Tool::Resolvectl => "systemd",
            Tool::Pkexec => "polkit",
            Tool::Unshare => "util-linux",
            Tool::Resolvconf => "openresolv",
            Tool::Install | Tool::Rm => "coreutils",
            Tool::Dpkg => "dpkg",
            Tool::Rpm => "rpm",
        }
    }

    /// Whether the core feature set needs the tool (others are optional).
    pub fn required(self) -> bool {
        matches!(self, Tool::Ip | Tool::Ping)
    }

    /// Resolve the absolute path of the tool from [`SYSTEM_BIN_DIRS`].
    pub fn resolve(self) -> Option<PathBuf> {
        resolve_in(SYSTEM_BIN_DIRS.iter().map(Path::new), self.binary())
    }
}

fn resolve_in<'a>(dirs: impl Iterator<Item = &'a Path>, name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    dirs.map(|d| d.join(name)).find(|p| {
        std::fs::metadata(p)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    })
}

/// A fully specified invocation of an allow-listed tool.
#[derive(Debug, Clone)]
pub struct CommandSpec {
    pub tool: Tool,
    pub args: Vec<OsString>,
    pub stdin: Option<Vec<u8>>,
    pub timeout: Duration,
}

impl CommandSpec {
    /// New spec with a 30 second default timeout.
    pub fn new(tool: Tool) -> Self {
        Self {
            tool,
            args: Vec::new(),
            stdin: None,
            timeout: Duration::from_secs(30),
        }
    }

    /// Append one argument.
    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    /// Append several arguments.
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    /// Provide bytes on stdin.
    pub fn stdin(mut self, data: Vec<u8>) -> Self {
        self.stdin = Some(data);
        self
    }

    /// Override the timeout.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Human readable rendering for logs (arguments are shown, stdin is not).
    pub fn display(&self) -> String {
        let mut s = String::from(self.tool.binary());
        for a in &self.args {
            s.push(' ');
            s.push_str(&a.to_string_lossy());
        }
        s
    }
}

/// Captured result of a finished process.
#[derive(Debug, Clone, Default)]
pub struct CommandOutput {
    /// Exit code, `None` if killed by a signal.
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl CommandOutput {
    /// Exit code 0.
    pub fn success(&self) -> bool {
        self.status == Some(0)
    }
}

/// Replaceable process-execution boundary. Production code uses
/// [`SystemRunner`]; tests use [`MockRunner`].
pub trait CommandRunner: Send + Sync {
    /// Run the command to completion (non-zero exit is *not* an error here).
    fn run(&self, spec: &CommandSpec) -> CoreResult<CommandOutput>;

    /// Whether the tool is available.
    fn has_tool(&self, tool: Tool) -> bool;
}

/// Executes real processes.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemRunner;

impl CommandRunner for SystemRunner {
    fn run(&self, spec: &CommandSpec) -> CoreResult<CommandOutput> {
        let tool = spec.tool.binary();
        let path = spec.tool.resolve().ok_or(CoreError::ToolMissing(tool))?;
        tracing::debug!(command = %spec.display(), "exec");

        let mut child = Command::new(&path)
            .args(&spec.args)
            .env_clear()
            .env("PATH", "/usr/bin:/usr/sbin:/bin:/sbin")
            .env("LC_ALL", "C")
            .env("LANG", "C")
            .stdin(if spec.stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|source| CoreError::Spawn { tool, source })?;

        if let (Some(data), Some(mut stdin)) = (spec.stdin.as_ref(), child.stdin.take()) {
            stdin
                .write_all(data)
                .map_err(|source| CoreError::Spawn { tool, source })?;
            // stdin dropped here -> EOF for the child
        }

        let out_reader = child.stdout.take().map(spawn_reader);
        let err_reader = child.stderr.take().map(spawn_reader);

        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if start.elapsed() >= spec.timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CoreError::Timeout {
                        tool,
                        secs: spec.timeout.as_secs(),
                    });
                }
                Ok(None) => thread::sleep(Duration::from_millis(15)),
                Err(source) => return Err(CoreError::Spawn { tool, source }),
            }
        };

        let stdout = join_reader(out_reader, tool)?;
        let stderr = join_reader(err_reader, tool)?;
        Ok(CommandOutput {
            status: status.code(),
            stdout,
            stderr,
        })
    }

    fn has_tool(&self, tool: Tool) -> bool {
        tool.resolve().is_some()
    }
}

type Reader = thread::JoinHandle<Result<Vec<u8>, bool>>;

fn spawn_reader<R: Read + Send + 'static>(mut r: R) -> Reader {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            match r.read(&mut chunk) {
                Ok(0) => return Ok(buf),
                Ok(n) => {
                    if buf.len() + n > MAX_OUTPUT_BYTES {
                        return Err(true);
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                Err(_) => return Ok(buf),
            }
        }
    })
}

fn join_reader(reader: Option<Reader>, tool: &'static str) -> CoreResult<String> {
    let Some(handle) = reader else {
        return Ok(String::new());
    };
    match handle.join() {
        Ok(Ok(bytes)) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Ok(Err(_)) => Err(CoreError::OutputTooLarge {
            tool,
            limit: MAX_OUTPUT_BYTES,
        }),
        Err(_) => Err(CoreError::Parse {
            tool,
            reason: "output reader panicked".into(),
        }),
    }
}

/// `(tool, optional argument substring, scripted result)`.
type MockResponse = (Tool, Option<String>, CoreResult<CommandOutput>);

/// Scripted runner for tests: returns canned outputs keyed by tool and records
/// every invocation. Never touches the real system.
#[derive(Debug, Clone, Default)]
pub struct MockRunner {
    responses: Arc<Mutex<Vec<MockResponse>>>,
    missing: Arc<Mutex<Vec<Tool>>>,
    calls: Arc<Mutex<Vec<CommandSpec>>>,
}

impl MockRunner {
    /// Empty mock: every tool exists but has no scripted output.
    pub fn new() -> Self {
        Self::default()
    }

    /// Respond to any invocation of `tool` with `stdout` and exit code 0.
    pub fn respond(self, tool: Tool, stdout: &str) -> Self {
        self.push(
            tool,
            None,
            Ok(CommandOutput {
                status: Some(0),
                stdout: stdout.into(),
                stderr: String::new(),
            }),
        )
    }

    /// Respond only when the joined argument string contains `needle`.
    pub fn respond_when(self, tool: Tool, needle: &str, stdout: &str) -> Self {
        self.push(
            tool,
            Some(needle.into()),
            Ok(CommandOutput {
                status: Some(0),
                stdout: stdout.into(),
                stderr: String::new(),
            }),
        )
    }

    /// Respond with a failing exit status.
    pub fn fail(self, tool: Tool, code: i32, stderr: &str) -> Self {
        self.push(
            tool,
            None,
            Ok(CommandOutput {
                status: Some(code),
                stdout: String::new(),
                stderr: stderr.into(),
            }),
        )
    }

    /// Mark a tool as not installed.
    pub fn without(self, tool: Tool) -> Self {
        if let Ok(mut m) = self.missing.lock() {
            m.push(tool);
        }
        self
    }

    fn push(self, tool: Tool, needle: Option<String>, out: CoreResult<CommandOutput>) -> Self {
        if let Ok(mut r) = self.responses.lock() {
            r.push((tool, needle, out));
        }
        self
    }

    /// All recorded invocations.
    pub fn calls(&self) -> Vec<CommandSpec> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }
}

impl CommandRunner for MockRunner {
    fn run(&self, spec: &CommandSpec) -> CoreResult<CommandOutput> {
        if let Ok(mut c) = self.calls.lock() {
            c.push(spec.clone());
        }
        if !self.has_tool(spec.tool) {
            return Err(CoreError::ToolMissing(spec.tool.binary()));
        }
        let joined = spec.display();
        let responses = self.responses.lock().map_err(|_| CoreError::Parse {
            tool: spec.tool.binary(),
            reason: "mock poisoned".into(),
        })?;
        let found = responses
            .iter()
            .rev()
            .find(|(t, needle, _)| {
                *t == spec.tool && needle.as_ref().is_some_and(|n| joined.contains(n.as_str()))
            })
            .or_else(|| {
                responses
                    .iter()
                    .rev()
                    .find(|(t, needle, _)| *t == spec.tool && needle.is_none())
            });
        match found {
            Some((_, _, Ok(out))) => Ok(out.clone()),
            Some((_, _, Err(_))) | None => Ok(CommandOutput {
                status: Some(1),
                stdout: String::new(),
                stderr: format!("mock: no response scripted for {joined}"),
            }),
        }
    }

    fn has_tool(&self, tool: Tool) -> bool {
        self.missing
            .lock()
            .map(|m| !m.contains(&tool))
            .unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_only_from_fixed_dirs() {
        let dir = std::env::temp_dir();
        assert!(
            resolve_in(
                [dir.as_path()].into_iter(),
                "definitely-not-a-real-tool-xyz"
            )
            .is_none()
        );
    }

    #[test]
    fn mock_records_and_matches() {
        let m = MockRunner::new().respond(Tool::Ip, "default").respond_when(
            Tool::Ip,
            "route get",
            "special",
        );
        let out = m
            .run(&CommandSpec::new(Tool::Ip).args(["route", "get", "1.1.1.1"]))
            .ok();
        assert_eq!(out.map(|o| o.stdout).as_deref(), Some("special"));
        let out = m.run(&CommandSpec::new(Tool::Ip).arg("addr")).ok();
        assert_eq!(out.map(|o| o.stdout).as_deref(), Some("default"));
        assert_eq!(m.calls().len(), 2);
    }

    #[test]
    fn mock_missing_tool() {
        let m = MockRunner::new().without(Tool::Mtr);
        assert!(matches!(
            m.run(&CommandSpec::new(Tool::Mtr)),
            Err(CoreError::ToolMissing("mtr"))
        ));
        assert!(!m.has_tool(Tool::Mtr));
    }

    #[test]
    fn arguments_are_not_shell_interpreted() {
        // `ip` exists on every supported system; if it does not, skip.
        if Tool::Ip.resolve().is_none() {
            return;
        }
        let spec = CommandSpec::new(Tool::Ip).args([
            "-j",
            "route",
            "get",
            "1.1.1.1;touch /tmp/wraith-pwned",
        ]);
        let out = SystemRunner.run(&spec);
        assert!(out.map(|o| !o.success()).unwrap_or(true));
        assert!(!Path::new("/tmp/wraith-pwned").exists());
    }

    #[test]
    fn system_runner_times_out() {
        if Tool::Ping.resolve().is_none() {
            return;
        }
        let spec = CommandSpec::new(Tool::Ping)
            .args(["-n", "-c", "50", "-i", "0.2", "127.0.0.1"])
            .timeout(Duration::from_millis(300));
        assert!(matches!(
            SystemRunner.run(&spec),
            Err(CoreError::Timeout { .. })
        ));
    }
}
