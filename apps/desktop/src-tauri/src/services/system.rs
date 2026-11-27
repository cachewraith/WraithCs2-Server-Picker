//! System overview: interfaces, routes, WireGuard, processes, DNS.

use std::net::IpAddr;
use std::path::Path;

use chrono::Utc;
use wraith_core::exec::CommandRunner;
use wraith_network::interfaces::{InterfaceKind, list_interfaces};
use wraith_network::{dns, processes, routes};

use crate::errors::AppResult;
use crate::models::{SystemStatus, WireGuardInterface};
use crate::state::AppState;

/// Address used to ask the kernel "where does internet traffic go?".
pub const INTERNET_PROBE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(1, 1, 1, 1));

/// Collect a status snapshot (no network traffic, no root).
pub async fn status(state: &AppState) -> AppResult<SystemStatus> {
    let profiles = state.db.list_vpn_profiles().await?;
    let status = state
        .blocking(move |r: &dyn CommandRunner| {
            let interfaces = list_interfaces(r)?;
            let default_routes = routes::default_routes(r).unwrap_or_default();
            let internet = routes::route_get(r, INTERNET_PROBE).ok();
            let wireguard: Vec<WireGuardInterface> = interfaces
                .iter()
                .filter(|i| i.kind == InterfaceKind::WireGuard)
                .map(|i| WireGuardInterface {
                    name: i.name.clone(),
                    up: i.up,
                    addresses: i.addresses.clone(),
                    profile_id: profiles
                        .iter()
                        .find(|p| p.interface_name == i.name)
                        .map(|p| p.id),
                })
                .collect();
            let internet_interface = internet.as_ref().and_then(|r| r.device.clone());
            let vpn_full_tunnel = internet_interface
                .clone()
                .filter(|d| wireguard.iter().any(|w| &w.name == d));
            Ok(SystemStatus {
                interfaces,
                default_routes,
                internet_gateway: internet.and_then(|r| r.gateway),
                internet_interface,
                wireguard,
                vpn_full_tunnel,
                processes: processes::scan(Path::new("/proc")),
                dns: dns::dns_config(r),
                collected_at: Utc::now(),
            })
        })
        .await?;
    Ok(status)
}
