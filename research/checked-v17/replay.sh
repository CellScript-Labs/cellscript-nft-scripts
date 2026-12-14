#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
: "${CELLC:?use the absolute path to cellc built at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" ]]
case "${1:-}" in
  '') (cd "$lab" && sha256sum --check receipts.sha256) ;;
  --fresh) : "${CKB_BIN:?supply the absolute path to the local node built at node/ckb.rev}"
    [[ "$CKB_BIN" = /* && -x "$CKB_BIN" ]] ;;
  *) echo 'usage: replay.sh [--fresh]' >&2; exit 2 ;;
esac
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/checked-v17.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
"$repo/scripts/study-deps.sh" "$repo"
test "$(git -C .deps/cellscript rev-parse HEAD)" = "$(cat compiler.rev)"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/checked-v17-cargo"}
export ARTIFACT_DIR="$stage/target/compiled"
mkdir -p target
args=()
mkdir "$stage/application"
git -C "$repo" archive "$(cat "$lab/translation.rev")" | tar -xf - -C "$stage/application"
node "$lab/check.mjs" "$CELLC" "$stage/application" "$ARTIFACT_DIR"
mkdir -p target/artifacts
mkdir -p "target/oracle/reference/build/release"
cp "${REFERENCE_DIR:-$repo/target}/oracle/reference/build/release/issuer-type" "target/oracle/reference/build/release/issuer-type"
mkdir -p "target/oracle/reference/build/release"
cp "${REFERENCE_DIR:-$repo/target}/oracle/reference/build/release/class-type" "target/oracle/reference/build/release/class-type"
mkdir -p "target/oracle/reference/build/release"
cp "${REFERENCE_DIR:-$repo/target}/oracle/reference/build/release/nft-type" "target/oracle/reference/build/release/nft-type"
cp "$ARTIFACT_DIR/src_contracts.cell-issuer.elf" "target/artifacts/issuer-type"
cp "$ARTIFACT_DIR/src_contracts.cell-class.elf" "target/artifacts/class-type"
cp "$ARTIFACT_DIR/src_contracts.cell-nft.elf" "target/artifacts/nft-type"
sha256sum --check "$lab/programs.sha256"
if [[ ${1:-} == --fresh ]]; then
  test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)"
  RUN_DIR=$(mktemp -d "$repo/target/v17-receipts.XXXXXXXX")
  export RUN_DIR
  printf 'Disposable private chain and receipts in %s\n' "$RUN_DIR"
  cargo run --locked --manifest-path node/Cargo.toml -- "${args[@]}"
else
  export RUN_DIR="$stage/receipts"
  mkdir "$RUN_DIR"
  cp "$lab/receipts/"*.json "$RUN_DIR/"
fi
CHECK_FRESH_NODE="${1:-}" node --input-type=module <<'JS'
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const read = p => readFileSync(p, 'utf8');
for (const file of ['signed.json']) {
  const report = JSON.parse(read(process.env.RUN_DIR + '/' + file));
  assert.equal(report.revision, read('node/ckb.rev').trim());
  const sha = process.env.CHECK_FRESH_NODE
    ? createHash('sha256').update(readFileSync(process.env.CKB_BIN)).digest('hex')
    : '4920513cd602d55393c860a20502a1b20b472a8d5b81d06f63579933585c21bb';
  assert.equal(report.binary_sha256, '0x' + sha);
}
JS
export NFT_RECEIPT="$RUN_DIR/signed.json"
cargo test --locked --manifest-path node/Cargo.toml receipts::signed_history -- --exact | tee replay.log
grep -Fq 'test result: ok. 1 passed; 0 failed;' replay.log
