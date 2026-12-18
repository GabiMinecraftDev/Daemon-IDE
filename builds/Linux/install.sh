#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PROJECT_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)
BUILD_DIR="$PROJECT_ROOT/target/x86_64-unknown-linux-gnu/release"
APP_DIR="$HOME/.local/opt/daemonide"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
ICON_DIR="$DATA_DIR/icons/hicolor/256x256/apps"
DESKTOP_DIR="$DATA_DIR/applications"

if [ ! -f "$BUILD_DIR/daemonide" ]; then
    printf 'Build Linux introuvable : %s\nLancez builds/Linux/build-linux.sh avant l’installation.\n' "$BUILD_DIR/daemonide" >&2
    exit 1
fi

if [ ! -f "$PROJECT_ROOT/icons/icon.png" ]; then
    printf 'Icône Linux introuvable : %s\n' "$PROJECT_ROOT/icons/icon.png" >&2
    exit 1
fi

mkdir -p "$APP_DIR" "$ICON_DIR" "$DESKTOP_DIR"
install -m 755 "$BUILD_DIR/daemonide" "$APP_DIR/daemonide"
install -m 644 "$PROJECT_ROOT/icons/icon.png" "$ICON_DIR/daemonide.png"

ESCAPED_EXEC=$(printf '%s' "$APP_DIR/daemonide" | sed 's/\\/\\\\/g; s/"/\\"/g; s/`/\\`/g; s/\$/\\$/g')
cat > "$DESKTOP_DIR/daemonide.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=Daemon IDE
GenericName=Code Editor
Comment=LightWeight Code Editor
Exec=$ESCAPED_EXEC
TryExec=$ESCAPED_EXEC
Path=$APP_DIR
Icon=$ICON_DIR/daemonide.png
Terminal=false
StartupNotify=true
StartupWMClass=daemonide
Categories=Development;IDE;
EOF

chmod 644 "$DESKTOP_DIR/daemonide.desktop"

printf 'Daemon IDE installé dans %s\n' "$APP_DIR"
printf 'Raccourci et icône installés dans %s\n' "$DESKTOP_DIR"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$DESKTOP_DIR" || true
fi
