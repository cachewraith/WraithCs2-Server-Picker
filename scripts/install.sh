#!/usr/bin/env bash
# WraithCs2-Server-Picker installer for Ubuntu/Debian, Fedora and Arch Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/cachewraith/WraithCs2-Server-Picker/main/scripts/install.sh | bash
#   bash install.sh uninstall
#
# Picks the right package for your distribution from the latest GitHub release:
#   Debian/Ubuntu → .deb (apt), Fedora → .rpm (dnf), Arch and others → AppImage
#   in ~/.local/bin with a menu entry. After that, updates are installed from
#   inside the app (Settings → Updates); no need to come back here.
set -euo pipefail
REPO="cachewraith/WraithCs2-Server-Picker"
APPIMAGE_DIR="$HOME/.local/bin"
APPIMAGE="$APPIMAGE_DIR/WraithCs2-Server-Picker.AppImage"
DESKTOP_FILE="$HOME/.local/share/applications/wraithcs2-server-picker.desktop"
ICON_FILE="$HOME/.local/share/icons/hicolor/128x128/apps/wraithcs2-server-picker.png"

say() { printf '\033[1m==>\033[0m %s\n' "$*"; }
die() { printf '\033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }
[ "$(uname -s)" = Linux ] || die "Linux only"
[ "$(uname -m)" = x86_64 ] || die "only x86_64 builds are published"

family() {
  local id like; id="$( . /etc/os-release; echo "${ID:-}")"; like="$( . /etc/os-release; echo "${ID_LIKE:-}")"
  case " $id $like " in
    *" debian "*|*" ubuntu "*) echo debian ;;
    *" fedora "*|*" rhel "*) echo fedora ;;
    *) echo appimage ;;
  esac
}

asset_url() { # suffix
  curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
    | grep -o "\"browser_download_url\": *\"[^\"]*$1\"" | head -1 | sed 's/.*"\(https[^"]*\)"/\1/'
}

uninstall() {
  case "$(family)" in
    debian) dpkg -s wraith-cs2-server-picker >/dev/null 2>&1 && sudo apt remove -y wraith-cs2-server-picker ;;
    fedora) rpm -q wraith-cs2-server-picker >/dev/null 2>&1 && sudo dnf remove -y wraith-cs2-server-picker ;;
  esac
  if [ -f "$APPIMAGE" ]; then
    rm -f "$APPIMAGE" "$DESKTOP_FILE" "$ICON_FILE"
    [ -e /usr/local/lib/wraithcs2 ] && sudo rm -rf /usr/local/lib/wraithcs2
    sudo nft delete table inet wraithcs2 2>/dev/null || true
  fi
  say "Uninstalled. Your data is kept in ~/.config/wraithcs2 ~/.local/share/wraithcs2 ~/.cache/wraithcs2 (delete manually if wanted)."
}

[ "${1:-}" = uninstall ] && { uninstall; exit 0; }

tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
case "$(family)" in
  debian)
    url="$(asset_url '_amd64.deb')"; [ -n "$url" ] || die "no .deb found in the latest release"
    say "Downloading $(basename "$url")"; curl -fL --progress-bar -o "$tmp/app.deb" "$url"
    say "Installing with apt (asks for your password)"; sudo apt install -y "$tmp/app.deb" ;;
  fedora)
    url="$(asset_url '.x86_64.rpm')"; [ -n "$url" ] || die "no .rpm found in the latest release"
    say "Downloading $(basename "$url")"; curl -fL --progress-bar -o "$tmp/app.rpm" "$url"
    say "Installing with dnf (asks for your password)"; sudo dnf install -y "$tmp/app.rpm" ;;
  *)
    url="$(asset_url '_amd64.AppImage')"; [ -n "$url" ] || die "no AppImage found in the latest release"
    mkdir -p "$APPIMAGE_DIR" "$(dirname "$DESKTOP_FILE")" "$(dirname "$ICON_FILE")"
    say "Downloading $(basename "$url")"; curl -fL --progress-bar -o "$APPIMAGE" "$url"; chmod +x "$APPIMAGE"
    curl -fsSL -o "$ICON_FILE" "https://raw.githubusercontent.com/$REPO/main/apps/desktop/src-tauri/icons/128x128.png" || true
    cat > "$DESKTOP_FILE" <<DESK
[Desktop Entry]
Type=Application
Name=WraithCs2 Server Picker
Comment=CS2 network diagnostics, WireGuard and Steam relay inspection
Exec=$APPIMAGE
Icon=wraithcs2-server-picker
Categories=Network;Utility;
Terminal=false
DESK
    if ! { ldconfig -p 2>/dev/null | grep -q libfuse.so.2; }; then
      say "AppImages need FUSE 2: install 'fuse2' (Arch) / 'libfuse2t64' (Ubuntu 24.04) / 'fuse-libs' (Fedora)"
    fi
    say "Installed to $APPIMAGE (menu entry added)" ;;
esac
say "Done. Start 'WraithCs2 Server Picker' from your app menu. Updates: Settings → Updates inside the app."
