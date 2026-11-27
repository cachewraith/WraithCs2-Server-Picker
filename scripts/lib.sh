# Shared helpers for scripts/*.sh (sourced, not executed).
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DESKTOP="$ROOT/apps/desktop"
if [ -t 1 ]; then B=$'\e[1m'; G=$'\e[32m'; Y=$'\e[33m'; R=$'\e[31m'; N=$'\e[0m'; else B=; G=; Y=; R=; N=; fi
info() { printf '%s==>%s %s\n' "$B" "$N" "$*"; }
ok()   { printf '  %s✓%s %s\n' "$G" "$N" "$*"; }
warn() { printf '  %s!%s %s\n' "$Y" "$N" "$*"; }
fail() { printf '  %s✗%s %s\n' "$R" "$N" "$*"; }
die()  { printf '%serror:%s %s\n' "$R" "$N" "$*" >&2; exit 1; }

# Bun if installed, otherwise npm.
js_pm() { if command -v bun >/dev/null 2>&1; then echo bun; elif command -v npm >/dev/null 2>&1; then echo npm; else echo ""; fi; }
js_run() { local pm; pm="$(js_pm)"; if [ "$pm" = bun ]; then bun run "$@"; else npm run "$@"; fi; }
js_install() { local pm; pm="$(js_pm)"; (cd "$DESKTOP" && if [ "$pm" = bun ]; then bun install; else npm install; fi); }
