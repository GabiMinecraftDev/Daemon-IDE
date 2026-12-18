#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PROJECT_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)

cd "$PROJECT_ROOT"
cargo build --release --target aarch64-apple-darwin

printf 'Build macOS terminé : %s/target/aarch64-apple-darwin/release/daemonide\n' "$PROJECT_ROOT"
