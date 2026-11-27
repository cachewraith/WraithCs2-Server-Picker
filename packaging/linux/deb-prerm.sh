#!/bin/sh
# Debian prerm: on removal (not upgrade), undo everything the app may have
# changed: its own nftables table and WireGuard tunnels it started.
set -e
case "$1" in
  remove|purge|deconfigure)
    if command -v nft >/dev/null 2>&1; then nft delete table inet wraithcs2 2>/dev/null || true; fi
    for f in /run/wraithcs2/*.conf; do
      [ -e "$f" ] || continue
      wg-quick down "$f" 2>/dev/null || true
      rm -f "$f"
    done
    ;;
esac
exit 0
