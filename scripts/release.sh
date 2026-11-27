#!/usr/bin/env bash
# Prepare a release: bump the version everywhere, run all checks, commit and tag.
#   ./scripts/release.sh 0.2.0
# Then push:  git push origin main && git push origin v0.2.0
# The GitHub "Release" workflow builds AppImage/.deb/.rpm, signs them and
# publishes latest.json, which installed apps use to offer the update.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "$ROOT"
VERSION="${1:-}"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || die "usage: scripts/release.sh <semver>, e.g. 0.2.0"
[ -z "$(git status --porcelain)" ] || die "working tree is not clean"
git rev-parse "v$VERSION" >/dev/null 2>&1 && die "tag v$VERSION already exists"

info "Bumping version to $VERSION"
sed -i -E "0,/^version = \"[^\"]+\"/s//version = \"$VERSION\"/" Cargo.toml
python3 -I - "$VERSION" <<'PY'
import json, sys
v = sys.argv[1]
for p in ("apps/desktop/package.json", "apps/desktop/src-tauri/tauri.conf.json"):
    d = json.load(open(p)); d["version"] = v
    json.dump(d, open(p, "w"), indent=2); open(p, "a").write("\n")
PY
cargo update -w -q

"$ROOT/scripts/test.sh"

git add -A
git commit -m "chore(release): v$VERSION"
git tag -a "v$VERSION" -m "WraithCs2-Server-Picker v$VERSION"
ok "Tagged v$VERSION. Publish with:"
echo "    git push origin HEAD && git push origin v$VERSION"
