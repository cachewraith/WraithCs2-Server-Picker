#!/usr/bin/env bash
# Verify build and runtime dependencies. Never installs anything and never
# needs root; prints the exact pacman commands for anything missing.
set -uo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

missing_required=()
missing_pkgs=()

need_cmd() { # cmd package required(1/0) purpose
  if command -v "$1" >/dev/null 2>&1; then ok "$1"
  elif [ "$3" = 1 ]; then fail "$1 missing (required: $4) — package $2"; missing_required+=("$1"); missing_pkgs+=("$2")
  else warn "$1 missing (optional: $4) — package $2"; missing_pkgs+=("$2"); fi
}

need_pc() { # pkg-config-name package
  if pkg-config --exists "$1" 2>/dev/null; then ok "$1 (pkg-config)"
  else fail "$1 missing (required to build Tauri) — package $2"; missing_required+=("$1"); missing_pkgs+=("$2"); fi
}

info "Toolchain"
need_cmd rustc rust 1 "Rust compiler (or install via rustup)"
need_cmd cargo rust 1 "Rust build tool"
need_cmd pkg-config pkgconf 1 "locating system libraries"
if [ -n "$(js_pm)" ]; then ok "JavaScript package manager: $(js_pm)"; else fail "neither bun nor npm found — package bun or npm"; missing_required+=("bun/npm"); missing_pkgs+=("npm"); fi

info "Tauri system libraries"
need_pc webkit2gtk-4.1 webkit2gtk-4.1
need_pc gtk+-3.0 gtk3
need_pc libsoup-3.0 libsoup3
need_pc javascriptcoregtk-4.1 webkit2gtk-4.1
need_pc openssl openssl
need_pc librsvg-2.0 librsvg

info "Runtime tools"
need_cmd ip iproute2 1 "interfaces and routes"
need_cmd ping iputils 1 "latency tests"
need_cmd traceroute traceroute 0 "path discovery"
need_cmd mtr mtr 0 "per-hop statistics"
need_cmd nft nftables 0 "firewall features"
need_cmd wg wireguard-tools 0 "WireGuard status"
need_cmd wg-quick wireguard-tools 0 "WireGuard connect/disconnect"
need_cmd pkexec polkit 0 "privilege escalation for the helper"
need_cmd unshare util-linux 0 "unprivileged nft syntax validation"
need_cmd resolvconf openresolv 0 "WireGuard profiles that set DNS="
need_cmd resolvectl systemd 0 "systemd-resolved inspection"

info "Environment"
if unshare --user --map-root-user --net -- true 2>/dev/null; then ok "unprivileged user namespaces available"; else warn "user namespaces unavailable: firewall preview validation will be skipped"; fi
agent=""
for a in hyprpolkitagent polkit-gnome-authentication-agent-1 polkit-kde-authentication-agent-1 lxqt-policykit-agent polkit-mate-authentication-agent-1 xfce-polkit lxpolkit soteria gnome-shell; do
  if pgrep -x "$a" >/dev/null 2>&1 || pgrep -f "/$a( |$)" >/dev/null 2>&1; then agent="$a"; break; fi
done
if [ -n "$agent" ]; then ok "polkit authentication agent: $agent"
else
  warn "no polkit authentication agent running: VPN connect and firewall changes cannot prompt for your password"
  warn "  Hyprland: sudo pacman -S hyprpolkitagent && add 'exec-once = systemctl --user start hyprpolkitagent' to hyprland.conf"
fi
if [ -x /usr/local/lib/wraithcs2/wraithcs2-helper ] || [ -x /usr/lib/wraithcs2/wraithcs2-helper ]; then ok "privileged helper installed"
else warn "privileged helper not installed (dev mode uses the build output; see scripts/install-helper.sh)"; fi

echo
if [ ${#missing_pkgs[@]} -gt 0 ]; then
  uniq_pkgs="$(printf '%s\n' "${missing_pkgs[@]}" | sort -u | tr '\n' ' ')"
  info "Install missing packages with:"
  echo "    sudo pacman -S --needed $uniq_pkgs"
fi
if [ ${#missing_required[@]} -gt 0 ]; then
  die "required dependencies missing: ${missing_required[*]}"
fi
ok "all required dependencies present"
