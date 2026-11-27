//! Tauri command handlers. Thin: validate arguments, call a service, return
//! typed data. Signatures are mirrored in `src/lib/services/api.ts`.

pub mod diagnostics;
pub mod firewall;
pub mod matchmaking;
pub mod regions;
pub mod settings;
pub mod system;
pub mod updates;
pub mod vpn;
