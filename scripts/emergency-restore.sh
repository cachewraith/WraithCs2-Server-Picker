#!/usr/bin/env bash
# Emergency recovery: remove everything the application may have changed.
#  * deletes nftables table inet wraithcs2 (and nothing else)
#  * stops WireGuard interfaces started by the app (/run/wraithcs2/*.conf)
# Your own firewall tables and WireGuard interfaces are not touched.
set -uo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

echo "This will run with sudo:"
echo "  nft delete table inet wraithcs2        (if it exists)"
for f in /run/wraithcs2/*.conf; do [ -e "$f" ] && echo "  wg-quick down $f"; done 2>/dev/null
read -r -p "Proceed? [y/N] " ans
[ "$ans" = y ] || [ "$ans" = Y ] || die "aborted"

if sudo nft list table inet wraithcs2 >/dev/null 2>&1; then
  sudo nft delete table inet wraithcs2 && ok "removed table inet wraithcs2"
else
  ok "table inet wraithcs2 not present"
fi
for f in $(sudo sh -c 'ls /run/wraithcs2/*.conf 2>/dev/null'); do
  sudo wg-quick down "$f" && sudo rm -f "$f" && ok "stopped $(basename "$f" .conf)"
done
ok "done. Check with: sudo nft list tables; ip -br link"
