#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
repo=research/admission
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
"$repo/prepare.sh" "${1:?provide the compiler checkout}" "${2:?provide the SDK checkout}"
./scripts/signed.sh
export CARGO_TARGET_DIR="$PWD/target/admission"
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
cargo fmt --manifest-path "$repo/Cargo.toml" --check
cargo build --locked --manifest-path "$repo/Cargo.toml" --bins --examples
"$CARGO_TARGET_DIR/debug/nft-admission"
cmp "$repo/evidence.json" target/nft-review/evidence.json
node "$repo/check.mjs"
export NFT_REVIEW=1 NFT_RECEIPT="$PWD/$repo/signed.json"
export CARGO_TARGET_DIR="$PWD/target/node"
cargo test --locked --manifest-path node/Cargo.toml
if [[ ${3:-} == --fresh ]]; then
  export CKB_BIN="${CKB_BIN:?supply the CKB executable matching node/ckb.rev}"
  RUN_DIR=$(mktemp -d "$PWD/target/devnet.XXXXXXXX")
  export RUN_DIR
  cargo run --locked --manifest-path node/Cargo.toml -- --review
  NFT_RECEIPT="$RUN_DIR/signed.json" cargo test --locked --manifest-path node/Cargo.toml
  printf 'Fresh verified history %s/signed.json\n' "$RUN_DIR"
fi
