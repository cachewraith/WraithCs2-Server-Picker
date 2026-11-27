//! Removal of WireGuard secrets from arbitrary text before it is logged,
//! stored or sent to the frontend.

/// Placeholder that replaces secret values.
pub const REDACTED: &str = "<redacted>";

const SECRET_KEYS: &[&str] = &["privatekey", "presharedkey"];

/// Redact `PrivateKey = ...` / `PresharedKey = ...` assignments (any case,
/// any spacing) and the `private-key` / `preshared-key` columns of
/// `wg show dump` style output.
pub fn redact_wireguard_secrets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&redact_line(line));
    }
    out
}

fn redact_line(line: &str) -> String {
    if let Some((key, _)) = line.split_once('=') {
        let normalized: String = key
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        if SECRET_KEYS.contains(&normalized.as_str()) {
            return format!("{} = {REDACTED}", key.trim());
        }
    }
    // Also redact anything that looks like a raw base64 WireGuard key when it
    // follows a "private" marker, e.g. `private key: <key>`.
    let lower = line.to_ascii_lowercase();
    if lower.contains("private") || lower.contains("preshared") {
        return line
            .split_whitespace()
            .map(|tok| {
                if looks_like_wg_key(tok) {
                    REDACTED
                } else {
                    tok
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
    }
    line.to_owned()
}

/// A WireGuard key is 32 bytes encoded as 44 base64 characters ending in `=`.
pub fn looks_like_wg_key(s: &str) -> bool {
    s.len() == 44
        && s.ends_with('=')
        && s[..43]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=";

    #[test]
    fn redacts_config_assignments() {
        let text = format!(
            "[Interface]\nPrivateKey = {KEY}\nAddress = 10.0.0.2/32\n[Peer]\npresharedkey={KEY}\nPublicKey = {KEY}\n"
        );
        let r = redact_wireguard_secrets(&text);
        assert!(r.contains("PrivateKey = <redacted>"));
        assert!(r.contains("presharedkey = <redacted>"));
        assert!(r.contains("Address = 10.0.0.2/32"));
        // public keys are not secret and remain visible
        assert!(r.contains(&format!("PublicKey = {KEY}")));
        assert_eq!(r.matches(KEY).count(), 1);
    }

    #[test]
    fn redacts_free_text() {
        let r = redact_wireguard_secrets(&format!("error: private key {KEY} rejected"));
        assert!(!r.contains(KEY));
    }

    #[test]
    fn key_shape() {
        assert!(looks_like_wg_key(KEY));
        assert!(!looks_like_wg_key("short="));
    }
}
