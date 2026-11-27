//! Replaceable nftables backends.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use wraith_core::exec::{CommandRunner, CommandSpec, Tool};
use wraith_core::privileged::FirewallPlan;

use crate::validate::validate_plan;
use crate::{FirewallError, FirewallResult, TABLE_FAMILY, TABLE_NAME};

/// Operations the firewall manager needs. Implemented by [`NftBackend`] (real
/// system, requires root) and [`MockFirewallBackend`] (tests).
pub trait FirewallBackend {
    /// `(family, name)` of every table. Read-only.
    fn list_tables(&self) -> FirewallResult<Vec<(String, String)>>;
    /// JSON dump of the application table, `None` if it does not exist.
    fn dump_app_table(&self) -> FirewallResult<Option<String>>;
    /// Validate a script without applying it.
    fn check(&self, script: &str) -> FirewallResult<()>;
    /// Apply a script atomically.
    fn apply(&self, script: &str) -> FirewallResult<()>;
}

/// Real `nft` backend. Must run as root (inside the privileged helper).
pub struct NftBackend<R: CommandRunner> {
    runner: R,
}

impl<R: CommandRunner> NftBackend<R> {
    /// Wrap a command runner.
    pub fn new(runner: R) -> Self {
        Self { runner }
    }

    fn nft(&self, args: &[&str], stdin: Option<&str>) -> FirewallResult<String> {
        let mut spec = CommandSpec::new(Tool::Nft)
            .args(args.iter().copied())
            .timeout(Duration::from_secs(20));
        if let Some(data) = stdin {
            spec = spec.stdin(data.as_bytes().to_vec());
        }
        let out = self.runner.run(&spec)?;
        if out.success() {
            Ok(out.stdout)
        } else {
            Err(FirewallError::Nft(out.stderr.trim().to_owned()))
        }
    }
}

impl<R: CommandRunner> FirewallBackend for NftBackend<R> {
    fn list_tables(&self) -> FirewallResult<Vec<(String, String)>> {
        crate::inspect::parse_table_list(&self.nft(&["-j", "list", "tables"], None)?)
    }

    fn dump_app_table(&self) -> FirewallResult<Option<String>> {
        let exists = self
            .list_tables()?
            .iter()
            .any(|(f, n)| f == TABLE_FAMILY && n == TABLE_NAME);
        if !exists {
            return Ok(None);
        }
        self.nft(&["-j", "list", "table", TABLE_FAMILY, TABLE_NAME], None)
            .map(Some)
    }

    fn check(&self, script: &str) -> FirewallResult<()> {
        self.nft(&["-c", "-f", "-"], Some(script))
            .map(|_| ())
            .map_err(|e| match e {
                FirewallError::Nft(msg) => FirewallError::Rejected(msg),
                other => other,
            })
    }

    fn apply(&self, script: &str) -> FirewallResult<()> {
        self.nft(&["-f", "-"], Some(script)).map(|_| ())
    }
}

/// Validates scripts with `nft -c` inside a throw-away unprivileged user and
/// network namespace (`unshare --user --map-root-user --net`). This needs no
/// root, cannot affect the host firewall and is used for previews.
pub struct NamespacedNftChecker<R: CommandRunner> {
    runner: R,
}

impl<R: CommandRunner> NamespacedNftChecker<R> {
    /// Wrap a command runner.
    pub fn new(runner: R) -> Self {
        Self { runner }
    }

    /// Whether `unshare` and `nft` are installed.
    pub fn available(&self) -> bool {
        self.runner.has_tool(Tool::Unshare) && self.runner.has_tool(Tool::Nft)
    }

    fn run_in_namespace(&self, script: &str, nft_args: &[&str]) -> FirewallResult<String> {
        let nft = Tool::Nft
            .resolve()
            .ok_or(wraith_core::CoreError::ToolMissing("nft"))?;
        let spec = CommandSpec::new(Tool::Unshare)
            .args(["--user", "--map-root-user", "--net", "--"])
            .arg(nft.into_os_string())
            .args(nft_args.iter().copied())
            .stdin(script.as_bytes().to_vec())
            .timeout(Duration::from_secs(20));
        let out = self.runner.run(&spec)?;
        if out.success() {
            Ok(out.stdout)
        } else {
            Err(FirewallError::Rejected(out.stderr.trim().to_owned()))
        }
    }

    /// `nft -c -f -` in an isolated namespace.
    pub fn check(&self, script: &str) -> FirewallResult<()> {
        self.run_in_namespace(script, &["-c", "-f", "-"])
            .map(|_| ())
    }
}

/// In-memory backend that simulates nftables for tests. It understands the
/// scripts produced by [`crate::render`] and can be told to fail.
#[derive(Clone, Default)]
pub struct MockFirewallBackend {
    inner: Arc<Mutex<MockState>>,
}

#[derive(Default)]
struct MockState {
    current: Option<FirewallPlan>,
    foreign_tables: Vec<(String, String)>,
    applied: Vec<String>,
    fail_check: bool,
    fail_apply: bool,
    corrupt_next_apply: bool,
}

impl MockFirewallBackend {
    /// Empty ruleset with one unrelated user table (`inet filter`).
    pub fn new() -> Self {
        let m = Self::default();
        m.with(|s| s.foreign_tables.push(("inet".into(), "filter".into())));
        m
    }

    fn with<T>(&self, f: impl FnOnce(&mut MockState) -> T) -> T {
        match self.inner.lock() {
            Ok(mut g) => f(&mut g),
            Err(p) => f(&mut p.into_inner()),
        }
    }

    /// Make `check` fail.
    pub fn fail_check(&self) {
        self.with(|s| s.fail_check = true);
    }
    /// Make `apply` fail (state unchanged, like nft's atomic transactions).
    pub fn fail_apply(&self) {
        self.with(|s| s.fail_apply = true);
    }
    /// The next apply "succeeds" but leaves different state behind.
    pub fn corrupt_next_apply(&self) {
        self.with(|s| s.corrupt_next_apply = true);
    }
    /// Current simulated plan.
    pub fn current(&self) -> Option<FirewallPlan> {
        self.with(|s| s.current.clone())
    }
    /// Scripts applied so far.
    pub fn applied(&self) -> Vec<String> {
        self.with(|s| s.applied.clone())
    }
    /// Unrelated tables (must never change).
    pub fn foreign_tables(&self) -> Vec<(String, String)> {
        self.with(|s| s.foreign_tables.clone())
    }
}

fn parse_rendered(script: &str) -> FirewallResult<Option<FirewallPlan>> {
    // Refuse anything that references another table: the mock doubles as a
    // guard in tests that the renderer never does so.
    for line in script.lines().map(str::trim) {
        if (line.starts_with("table ") || line.starts_with("delete ") || line.starts_with("flush"))
            && !line.contains("inet wraithcs2")
        {
            return Err(FirewallError::Rejected(format!(
                "mock: foreign statement {line:?}"
            )));
        }
    }
    if !script.contains("table inet wraithcs2 {") {
        return Ok(None);
    }
    let mut plan = FirewallPlan::default();
    let mut current_set = "";
    for line in script.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("set ") {
            current_set = rest.trim_end_matches(" {").trim();
        } else if let Some(rest) = line.strip_prefix("elements = {") {
            let ips = rest
                .trim_end_matches('}')
                .split(',')
                .filter_map(|s| s.trim().parse::<std::net::IpAddr>().ok());
            if current_set.starts_with("relay_block") {
                plan.block.extend(ips);
            } else {
                plan.observe.extend(ips);
            }
        }
    }
    Ok(Some(validate_plan(&plan, &[])?.to_plan()))
}

impl FirewallBackend for MockFirewallBackend {
    fn list_tables(&self) -> FirewallResult<Vec<(String, String)>> {
        Ok(self.with(|s| {
            let mut t = s.foreign_tables.clone();
            if s.current.is_some() {
                t.push((TABLE_FAMILY.into(), TABLE_NAME.into()));
            }
            t
        }))
    }

    fn dump_app_table(&self) -> FirewallResult<Option<String>> {
        Ok(self.with(|s| s.current.as_ref().map(plan_to_json)))
    }

    fn check(&self, script: &str) -> FirewallResult<()> {
        if self.with(|s| s.fail_check) {
            return Err(FirewallError::Rejected("mock: check failed".into()));
        }
        parse_rendered(script).map(|_| ())
    }

    fn apply(&self, script: &str) -> FirewallResult<()> {
        let parsed = parse_rendered(script)?;
        self.with(|s| {
            if s.fail_apply {
                return Err(FirewallError::Nft("mock: apply failed".into()));
            }
            s.applied.push(script.to_owned());
            s.current = if s.corrupt_next_apply {
                s.corrupt_next_apply = false;
                Some(FirewallPlan::default())
            } else {
                parsed
            };
            Ok(())
        })
    }
}

fn plan_to_json(plan: &FirewallPlan) -> String {
    let set = |name: &str, ips: Vec<String>| serde_json::json!({"set": {"family": "inet", "table": TABLE_NAME, "name": name, "elem": ips}});
    let v4 = |ips: &[std::net::IpAddr]| {
        ips.iter()
            .filter(|i| i.is_ipv4())
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    let v6 = |ips: &[std::net::IpAddr]| {
        ips.iter()
            .filter(|i| i.is_ipv6())
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    serde_json::json!({"nftables": [
        {"table": {"family": "inet", "name": TABLE_NAME}},
        set("relay_block_v4", v4(&plan.block)),
        set("relay_block_v6", v6(&plan.block)),
        set("relay_observe_v4", v4(&plan.observe)),
        set("relay_observe_v6", v6(&plan.observe)),
    ]})
    .to_string()
}
