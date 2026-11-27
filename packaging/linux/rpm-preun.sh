# RPM %preun: $1 is 0 on erase, >=1 on upgrade. Only clean up on erase.
if [ "$1" -eq 0 ]; then
  if command -v nft >/dev/null 2>&1; then nft delete table inet wraithcs2 2>/dev/null || true; fi
  for f in /run/wraithcs2/*.conf; do
    [ -e "$f" ] || continue
    wg-quick down "$f" 2>/dev/null || true
    rm -f "$f"
  done
fi
exit 0
