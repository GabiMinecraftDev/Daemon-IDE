#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PROJECT_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)

cd "$PROJECT_ROOT"
cargo build --release --target x86_64-unknown-linux-gnu

printf 'Build Linux terminé : %s/target/x86_64-unknown-linux-gnu/release/daemonide\n' "$PROJECT_ROOT"
