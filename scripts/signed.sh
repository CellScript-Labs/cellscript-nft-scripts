#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
./scripts/prepare.sh --node
if [[ ! -f target/artifacts/nft-type || ! -f target/oracle/reference/build/release/nft-type ]]; then
  ./scripts/check.sh
fi
sha256sum -c scripts/upstream.sha256
export CARGO_TARGET_DIR="$PWD/target/node"
cargo fmt --manifest-path node/Cargo.toml --check
unset NFT_REVIEW NFT_RECEIPT
cargo test --locked --manifest-path node/Cargo.toml
if [[ ${1:-} == --fresh ]]; then
  export CKB_BIN="${CKB_BIN:?supply the CKB executable matching node/ckb.rev}"
  RUN_DIR=$(mktemp -d "$PWD/target/devnet.XXXXXXXX")
  export RUN_DIR
  cargo run --locked --manifest-path node/Cargo.toml
  NFT_RECEIPT="$RUN_DIR/signed.json" cargo test --locked --manifest-path node/Cargo.toml
  printf 'Fresh verified history %s/signed.json\n' "$RUN_DIR"
fi
