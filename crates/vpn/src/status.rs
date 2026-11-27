//! Parsing of `wg show <iface> <field>` output. We query individual fields
//! (`public-key`, `listen-port`, `endpoints`, `latest-handshakes`, `transfer`)
//! instead of `dump`, because `dump` prints the interface private key.

use wraith_core::privileged::{WgPeerStatus, WgStatus};
use wraith_core::redact::looks_like_wg_key;

/// Raw outputs of the individual `wg show` field queries.
#[derive(Debug, Default, Clone)]
pub struct WgShowOutputs<'a> {
    pub public_key: &'a str,
    pub listen_port: &'a str,
    pub endpoints: &'a str,
    pub latest_handshakes: &'a str,
    pub transfer: &'a str,
}

/// Merge the field outputs into a [`WgStatus`].
pub fn parse_wg_show(interface: &str, out: &WgShowOutputs<'_>) -> WgStatus {
    let mut status = WgStatus {
        interface: interface.to_owned(),
        public_key: Some(out.public_key.trim())
            .filter(|k| looks_like_wg_key(k))
            .map(str::to_owned),
        listen_port: out.listen_port.trim().parse().ok(),
        peers: Vec::new(),
    };
    let peer = |status: &mut WgStatus, key: &str| -> Option<usize> {
        if !looks_like_wg_key(key) {
            return None;
        }
        if let Some(i) = status.peers.iter().position(|p| p.public_key == key) {
            return Some(i);
        }
        status.peers.push(WgPeerStatus {
            public_key: key.to_owned(),
            ..WgPeerStatus::default()
        });
        Some(status.peers.len() - 1)
    };
    for line in out.endpoints.lines() {
        let mut f = line.split('\t');
        if let (Some(k), Some(v)) = (f.next(), f.next())
            && let Some(i) = peer(&mut status, k)
        {
            status.peers[i].endpoint = (v != "(none)").then(|| v.to_owned());
        }
    }
    for line in out.latest_handshakes.lines() {
        let mut f = line.split('\t');
        if let (Some(k), Some(v)) = (f.next(), f.next())
            && let Some(i) = peer(&mut status, k)
        {
            status.peers[i].latest_handshake = v.parse::<u64>().ok().filter(|t| *t > 0);
        }
    }
    for line in out.transfer.lines() {
        let mut f = line.split('\t');
        if let (Some(k), Some(rx), Some(tx)) = (f.next(), f.next(), f.next())
            && let Some(i) = peer(&mut status, k)
        {
            status.peers[i].rx_bytes = rx.parse().unwrap_or(0);
            status.peers[i].tx_bytes = tx.parse().unwrap_or(0);
        }
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUB: &str = "xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=";
    const OWN: &str = "HIgo9xNzJMWLKASShiTqIybxZ0U3wGLiUeJ1PKf8ykw=";

    #[test]
    fn merges_fields() {
        let endpoints = format!("{PUB}\t203.0.113.10:51820\n");
        let hs = format!("{PUB}\t1764000000\n");
        let tr = format!("{PUB}\t1024\t2048\n");
        let s = parse_wg_show(
            "wraith-ru",
            &WgShowOutputs {
                public_key: OWN,
                listen_port: "51820\n",
                endpoints: &endpoints,
                latest_handshakes: &hs,
                transfer: &tr,
            },
        );
        assert_eq!(s.public_key.as_deref(), Some(OWN));
        assert_eq!(s.listen_port, Some(51820));
        assert_eq!(s.peers.len(), 1);
        assert_eq!(s.peers[0].endpoint.as_deref(), Some("203.0.113.10:51820"));
        assert_eq!(s.peers[0].latest_handshake, Some(1764000000));
        assert_eq!((s.peers[0].rx_bytes, s.peers[0].tx_bytes), (1024, 2048));
    }

    #[test]
    fn never_handshaked_and_garbage() {
        let s = parse_wg_show(
            "wg",
            &WgShowOutputs {
                latest_handshakes: &format!("{PUB}\t0\ngarbage line\n"),
                endpoints: &format!("{PUB}\t(none)\n"),
                ..Default::default()
            },
        );
        assert_eq!(s.peers.len(), 1);
        assert_eq!(s.peers[0].latest_handshake, None);
        assert_eq!(s.peers[0].endpoint, None);
    }
}
