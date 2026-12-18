#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PROJECT_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)

cd "$PROJECT_ROOT"
cargo build --release --target x86_64-pc-windows-gnu

printf 'Build Windows terminé : %s/target/x86_64-pc-windows-gnu/release/daemonide.exe\n' "$PROJECT_ROOT"
