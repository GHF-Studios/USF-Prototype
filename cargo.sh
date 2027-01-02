#!/usr/bin/env bash
set -euo pipefail

VAPOR_ROOT="/mnt/storage_alpha/Vapor"
TOOLCHAIN_BIN="$VAPOR_ROOT/tools/rustup/home/toolchains/1.101.0-x86_64-unknown-linux-gnu/bin"

export PATH="$TOOLCHAIN_BIN:$PATH"
export CARGO_HOME="$VAPOR_ROOT/tools/cargo/home"
export RUSTUP_HOME="$VAPOR_ROOT/tools/rustup/home"
export CARGO_TARGET_DIR="$VAPOR_ROOT/target/usf-prototype"

exec "$TOOLCHAIN_BIN/cargo" "$@"
