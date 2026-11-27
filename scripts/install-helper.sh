#!/usr/bin/env bash
# Install the privileged helper as a root-owned binary. Optional: without it
# the app can still do all unprivileged diagnostics. Run this yourself; the
# application never installs anything with root.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "$ROOT"
DEST=/usr/local/lib/wraithcs2/wraithcs2-helper
POLICY=/usr/share/polkit-1/actions/com.wraithcs2.helper.policy

info "Building helper (release)"
cargo build --release -p wraithcs2-helper

cat <<MSG

This will, using sudo:
  1. install target/release/wraithcs2-helper to $DEST (owner root, mode 0755)
  2. install packaging/com.wraithcs2.helper.policy to $POLICY
     (polkit asks for an administrator password every time; nothing is cached)

The helper accepts only a fixed set of JSON requests (firewall table
inet wraithcs2, wg-quick for imported profiles, wg status). See docs/SECURITY.md.
MSG
read -r -p "Proceed? [y/N] " ans
[ "$ans" = y ] || [ "$ans" = Y ] || die "aborted"
sudo install -D -o root -g root -m 0755 target/release/wraithcs2-helper "$DEST"
sudo install -D -o root -g root -m 0644 packaging/com.wraithcs2.helper.policy "$POLICY"
ok "installed. Restart the app; Settings should show 'Installed (root-owned)'."
echo "  Uninstall: sudo rm -f $DEST $POLICY && sudo rmdir /usr/local/lib/wraithcs2"
