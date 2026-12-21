#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $(uname -s) != Darwin || $(uname -m) != arm64 ]]; then
    echo 'Requires an Apple silicon Mac.' >&2
    exit 2
fi
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
PROFILE=release
if [[ "${1:-}" == --debug ]]; then PROFILE=debug; fi
if [[ $PROFILE == release ]]; then
    cargo build --locked --release --target aarch64-apple-darwin
    BINARY="$CARGO_TARGET_DIR/aarch64-apple-darwin/release/clean-uninstall"
else
    cargo build --locked
    BINARY="$CARGO_TARGET_DIR/debug/clean-uninstall"
fi
DEST="${APP_OUT:-$PWD/dist}"
APP="$DEST/clean uninstall for mac.app"
mkdir -p "$DEST"
if [[ -e "$APP" ]]; then
    echo "Destination exists; choose a fresh APP_OUT directory: $APP" >&2
    exit 1
fi
mkdir -p "$APP/Contents/"{MacOS,Resources}
install -m 0755 "$BINARY" "$APP/Contents/MacOS/clean-uninstall"
install -m 0644 assets/Info.plist "$APP/Contents/Info.plist"
install -m 0644 assets/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
if [[ -f docs/ThirdPartyNotices.txt ]]; then
    install -m 0644 docs/ThirdPartyNotices.txt "$APP/Contents/Resources/ThirdPartyNotices.txt"
fi
plutil -lint "$APP/Contents/Info.plist"
[[ $(lipo -archs "$APP/Contents/MacOS/clean-uninstall") == arm64 ]]
codesign --force --sign - --timestamp=none --options runtime "$APP"
codesign --verify --strict --verbose=2 "$APP"
echo "$APP"
