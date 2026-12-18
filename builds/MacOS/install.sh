#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PROJECT_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)
BUILD_DIR="$PROJECT_ROOT/target/aarch64-apple-darwin/release"
APP_DIR="$HOME/Applications/Daemon IDE.app"
CONTENTS_DIR="$APP_DIR/Contents"

if [ ! -f "$BUILD_DIR/daemonide" ]; then
    printf 'Build macOS introuvable : %s\nLancez builds/MacOS/build-mac.sh avant l’installation.\n' "$BUILD_DIR/daemonide" >&2
    exit 1
fi

if [ ! -f "$PROJECT_ROOT/icons/icon.icns" ]; then
    printf 'Icône macOS introuvable : %s\n' "$PROJECT_ROOT/icons/icon.icns" >&2
    exit 1
fi

mkdir -p "$CONTENTS_DIR/MacOS" "$CONTENTS_DIR/Resources"
install -m 755 "$BUILD_DIR/daemonide" "$CONTENTS_DIR/MacOS/daemonide"
install -m 644 "$PROJECT_ROOT/icons/icon.icns" "$CONTENTS_DIR/Resources/icon.icns"
cat > "$CONTENTS_DIR/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>daemonide</string>
    <key>CFBundleIconFile</key>
    <string>icon.icns</string>
    <key>CFBundleIdentifier</key>
    <string>app.daemonide.ide</string>
    <key>CFBundleName</key>
    <string>Daemon IDE</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0.0</string>
</dict>
</plist>
EOF

printf 'Daemon IDE installé dans %s\n' "$APP_DIR"
