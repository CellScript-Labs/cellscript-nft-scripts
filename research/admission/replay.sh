#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
lab=research/admission
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4} CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
"$lab/prepare.sh"
./scripts/signed.sh
export CARGO_TARGET_DIR="$PWD/target/admission-host"
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
cargo fmt --manifest-path "$lab/Cargo.toml" --check
cargo build --locked --manifest-path "$lab/Cargo.toml" --bins --examples
cargo run --locked --manifest-path "$lab/Cargo.toml"
cmp "$lab/evidence.json" target/nft-review/evidence.json
node "$lab/check.mjs"
