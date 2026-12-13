#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
current=$root/research/current
mkdir -p target
work=$(mktemp -d "$root/target/repin.XXXXXXXX")
echo "Isolated replay in $work"
compiler=${CELLSCRIPT_REPO:-"$work/compiler.git"}
if [[ -z ${CELLSCRIPT_REPO:-} ]]; then
  git init -q --bare "$compiler"
  git -C "$compiler" fetch --no-tags --depth=1 https://github.com/CellScript-Labs/CellScript.git "$(cat "$current/compiler.rev")"
fi
compiler=$(realpath "$compiler")
baseline=$(cat "$current/translation.rev")
git cat-file -e "$baseline^{commit}" || { echo 'Use a full Git clone.' >&2; exit 1; }
mkdir "$work/project"
git archive "$baseline" | tar -xf - -C "$work/project"
cd "$work/project"
ln -s "$root/.deps" .deps
mkdir -p "$root/.deps"
lab=research/admission
unset CARGO_TARGET_DIR NFT_REVIEW NFT_RECEIPT
if [[ -z ${CKB_SDK_REPO:-} ]]; then
  git init -q --bare "$work/sdk.git"
  git -C "$work/sdk.git" fetch --no-tags --depth=1 https://github.com/nervosnetwork/ckb-sdk-rust.git "$(cat "$lab/sdk.rev")"
  CKB_SDK_REPO="$work/sdk.git"
fi
node "$current/compare.mjs" "$lab" "$current" | tee "$work/comparison.json"
cmp "$current/comparison.json" "$work/comparison.json"
./scripts/signed.sh
cp "$current"/{compiler.rev,evidence.json} "$lab/"
cp "$current/signed.json" research/admission/
cp "$current/current.rs" "$lab/examples/"
"$lab/prepare.sh" "$compiler" "$CKB_SDK_REPO"
host="$PWD/target/current-host"
export SDK_CLI="$host/debug/examples/cellc"
cargo fmt --manifest-path "$lab/Cargo.toml" --check
CARGO_TARGET_DIR="$host" cargo build --locked --manifest-path "$lab/Cargo.toml" --bins --examples
"$host/debug/examples/current"
export NFT_REVIEW=1 NFT_RECEIPT="$PWD/$lab/signed.json" CARGO_TARGET_DIR="$PWD/target/node"
cargo test --locked --manifest-path node/Cargo.toml -- --test-threads=1 | tee target/current-vm.log
grep -Fq 'test result: ok. 1 passed;' target/current-vm.log
"$host/debug/nft-admission"
cmp "$lab/evidence.json" target/nft-review/evidence.json
node "$lab/check.mjs"
echo "Verified the signed deployment at $(cat "$lab/compiler.rev")"
