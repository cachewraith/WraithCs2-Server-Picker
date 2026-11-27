//! Application services: orchestration of the domain crates. Commands stay
//! thin and delegate here; services never touch UI concerns.

pub mod diagnostics;
pub mod firewall;
pub mod matchmaking;
pub mod monitor;
pub mod privileged;
pub mod sdr;
pub mod system;
pub mod uninstall;
pub mod updater;
pub mod verdict;
pub mod vpn;
