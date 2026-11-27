#!/usr/bin/env bash
# Verify build and runtime dependencies on Arch, Debian/Ubuntu and Fedora.
# Never installs anything and never needs root; prints the exact command.
#   ./scripts/check-deps.sh            build + runtime (developers)
#   ./scripts/check-deps.sh --runtime  runtime only (users of packages/AppImage)
set -uo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

FAMILY="$(distro_family)"
RUNTIME_ONLY=0; [ "${1:-}" = "--runtime" ] && RUNTIME_ONLY=1
missing_required=(); missing_pkgs=()

# pkg <arch> <debian> <fedora>
pkg() { case "$FAMILY" in arch) echo "$1";; debian) echo "$2";; fedora) echo "$3";; *) echo "$1";; esac; }

need_cmd() { # cmd package required(1/0) purpose
  if command -v "$1" >/dev/null 2>&1 || [ -x "/usr/sbin/$1" ] || [ -x "/sbin/$1" ]; then ok "$1"
  elif [ "$3" = 1 ]; then fail "$1 missing (required: $4) — package $2"; missing_required+=("$1"); missing_pkgs+=("$2")
  else warn "$1 missing (optional: $4) — package $2"; missing_pkgs+=("$2"); fi
}
need_pc() { # pkg-config-name package
  if pkg-config --exists "$1" 2>/dev/null; then ok "$1 (pkg-config)"
  else fail "$1 missing (required to build) — package $2"; missing_required+=("$1"); missing_pkgs+=("$2"); fi
}

info "Distribution: $(distro_name) [$FAMILY]"
[ "$FAMILY" = other ] && warn "unrecognised distribution: package names below follow Arch naming"

if [ "$RUNTIME_ONLY" = 0 ]; then
  info "Toolchain"
  if command -v cargo >/dev/null 2>&1; then ok "cargo ($(cargo --version | cut -d' ' -f2))"
  else fail "cargo missing — install Rust via https://rustup.rs (or package $(pkg rust rustup rust))"; missing_required+=("cargo"); fi
  need_cmd pkg-config "$(pkg pkgconf pkg-config pkgconf-pkg-config)" 1 "locating system libraries"
  need_cmd cc "$(pkg base-devel build-essential gcc)" 1 "C compiler for native crates"
  if [ -n "$(js_pm)" ]; then ok "JavaScript package manager: $(js_pm)"
  else fail "neither bun nor npm found"; missing_required+=("bun/npm"); missing_pkgs+=("npm"); fi

  info "Tauri build libraries"
  need_pc webkit2gtk-4.1 "$(pkg webkit2gtk-4.1 libwebkit2gtk-4.1-dev webkit2gtk4.1-devel)"
  need_pc gtk+-3.0 "$(pkg gtk3 libgtk-3-dev gtk3-devel)"
  need_pc libsoup-3.0 "$(pkg libsoup3 libsoup-3.0-dev libsoup3-devel)"
  need_pc javascriptcoregtk-4.1 "$(pkg webkit2gtk-4.1 libjavascriptcoregtk-4.1-dev javascriptcoregtk4.1-devel)"
  need_pc openssl "$(pkg openssl libssl-dev openssl-devel)"
  need_pc librsvg-2.0 "$(pkg librsvg librsvg2-dev librsvg2-devel)"
fi

info "Runtime tools"
need_cmd ip "$(pkg iproute2 iproute2 iproute)" 1 "interfaces and routes"
need_cmd ping "$(pkg iputils iputils-ping iputils)" 1 "latency tests"
need_cmd traceroute traceroute 0 "path discovery"
need_cmd mtr "$(pkg mtr mtr-tiny mtr)" 0 "per-hop statistics"
need_cmd nft nftables 0 "firewall features"
need_cmd wg wireguard-tools 0 "WireGuard status"
need_cmd wg-quick wireguard-tools 0 "WireGuard connect/disconnect"
need_cmd pkexec "$(pkg polkit pkexec polkit)" 0 "privilege escalation for the helper"
need_cmd unshare util-linux 0 "unprivileged nft syntax validation"
need_cmd resolvconf "$(pkg openresolv openresolv systemd-resolved)" 0 "WireGuard profiles that set DNS="

info "Environment"
if unshare --user --map-root-user --net -- true 2>/dev/null; then ok "unprivileged user namespaces available"
else warn "user namespaces unavailable (e.g. Ubuntu 24.04 AppArmor restriction): firewall previews are validated by the helper instead"; fi
agent=""
for a in hyprpolkitagent polkit-gnome-authentication-agent-1 polkit-kde-authentication-agent-1 lxqt-policykit-agent polkit-mate-authentication-agent-1 xfce-polkit lxpolkit soteria gnome-shell cinnamon; do
  if pgrep -x "$a" >/dev/null 2>&1 || pgrep -f "/$a( |$)" >/dev/null 2>&1; then agent="$a"; break; fi
done
if [ -n "$agent" ]; then ok "polkit authentication agent: $agent"
else
  warn "no polkit authentication agent running: VPN and firewall actions cannot ask for your password"
  case "${XDG_CURRENT_DESKTOP:-}" in
    *Hyprland*) warn "  $(pkg_install_cmd "$(pkg hyprpolkitagent hyprpolkitagent hyprpolkitagent)") and add 'exec-once = systemctl --user start hyprpolkitagent' to hyprland.conf" ;;
    *) warn "  install a polkit agent (e.g. $(pkg polkit-gnome policykit-1-gnome polkit-gnome)) and start it with your session" ;;
  esac
fi
if [ -x /usr/lib/wraithcs2/wraithcs2-helper ] || [ -x /usr/local/lib/wraithcs2/wraithcs2-helper ]; then ok "privileged helper installed"
else warn "privileged helper not installed (packages include it; dev mode uses the build output)"; fi

echo
if [ ${#missing_pkgs[@]} -gt 0 ]; then
  info "Install missing packages with:"
  echo "    $(pkg_install_cmd "$(printf '%s\n' "${missing_pkgs[@]}" | sort -u | tr '\n' ' ')")"
fi
[ ${#missing_required[@]} -gt 0 ] && die "required dependencies missing: ${missing_required[*]}"
ok "all required dependencies present"
