#!/bin/sh
# Build dist/ttlcd-<version>-linux-x64.tar.gz (ttlcd + ffmpeg + installer files + licenses).
#   needs the binary built by make-appimage.sh, and ffmpeg found the same way (FFMPEG=...)
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
FFMPEG=${FFMPEG:-}
[ -n "$FFMPEG" ] || for c in vendor/linux/ffmpeg "$HOME/.local/lib/ttlcd/ffmpeg"; do [ -x "$c" ] && FFMPEG=$c && break; done
[ -x "$FFMPEG" ] || { echo "ffmpeg not found (set FFMPEG=...)"; exit 1; }
BIN=${CARGO_TARGET_DIR:-target}/x86_64-unknown-linux-gnu/release/ttlcd
[ -f "$BIN" ] || { echo "$BIN not found (run make-appimage.sh first)"; exit 1; }

NAME="ttlcd-$VER-linux-x64"
TMP=$(mktemp -d)
D="$TMP/$NAME"
mkdir -p "$D/docs" "$D/LICENSES" dist
install -m 755 "$BIN" "$D/ttlcd"
install -m 755 "$FFMPEG" "$D/ffmpeg"
install -m 755 packaging/linux/install.sh packaging/linux/ttlcd-sleep "$D/"
install -m 644 packaging/linux/70-ttlcd.rules packaging/linux/ttlcd.desktop packaging/linux/ttlcd.png packaging/linux/ttlcd.service "$D/"
install -m 644 README.md README.pt-BR.md LICENSE THIRD-PARTY-NOTICES.md "$D/"
install -m 644 LICENSES/* "$D/LICENSES/"
install -m 644 docs/PROTOCOL.md docs/PROTOCOL.pt-BR.md "$D/docs/"
tar -czf "dist/$NAME.tar.gz" --owner=root:0 --group=root:0 -C "$TMP" "$NAME"
rm -rf "$TMP"
sha256sum "dist/$NAME.tar.gz"
