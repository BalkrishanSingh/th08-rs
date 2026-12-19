#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_DIR="${1:-$ROOT/target/dist/Touhou 8.app}"
PROFILE="${PROFILE:-release}"
BIN="$ROOT/target/$PROFILE/th08"
ICON_SRC="$ROOT/packaging/linux/th08.png"
ICON_TMP="$(mktemp -d)"
ICONSET="$ICON_TMP/th08.iconset"
trap 'rm -rf "$ICON_TMP"' EXIT

# Prefer the release git tag (`v0.2.1` -> `0.2.1`) per CONTRIBUTING.md; fall back to `[package].version`.
VERSION="$(git -C "$ROOT" describe --tags --abbrev=0 2>/dev/null | sed -n 's/^v\([0-9][0-9.]*\).*/\1/p' || true)"
if [[ -z "$VERSION" ]]; then
    VERSION="$(awk '/^\[package\]/{p=1; next} /^\[/{p=0} p && /^version = "/{sub(/^version = "/,""); sub(/".*/,""); print; exit}' "$ROOT/Cargo.toml")"
fi
if [[ -z "$VERSION" ]]; then
    echo "Could not determine app version" >&2
    exit 1
fi

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-12.0}"
if [[ "${SKIP_BUILD:-0}" != "1" ]]; then
    if [[ -n "${RUSTUP_TOOLCHAIN:-}" ]]; then
        (cd "$ROOT" && RUSTUP_TOOLCHAIN="$RUSTUP_TOOLCHAIN" cargo build --profile "$PROFILE")
    else
        (cd "$ROOT" && cargo build --profile "$PROFILE")
    fi
fi

rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "$BIN" "$APP_DIR/Contents/MacOS/th08"
chmod +x "$APP_DIR/Contents/MacOS/th08"
sed "s/__VERSION__/$VERSION/g" "$ROOT/packaging/macos/Info.plist" > "$APP_DIR/Contents/Info.plist"

mkdir -p "$ICONSET"
for sz in 16 32 128 256; do
    sips -z "$sz" "$sz" "$ICON_SRC" --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null
    sz2=$((sz * 2))
    sips -z "$sz2" "$sz2" "$ICON_SRC" --out "$ICONSET/icon_${sz}x${sz}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP_DIR/Contents/Resources/th08.icns"

codesign --force --deep --sign - "$APP_DIR" >/dev/null
echo "Built $APP_DIR"
