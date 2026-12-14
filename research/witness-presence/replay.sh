#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=${SOURCE_REPO:-$(cd "$lab/../.." && pwd)}
: "${CELLC:?use the absolute path to cellc at compiler.rev}"
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/witness-presence.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
git apply --unidiff-zero --whitespace=error-all "$lab/measure.patch"
"$repo/scripts/study-deps.sh" "$repo"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/presence-build"}
node "$lab/compile.mjs"
cargo test --locked --test paired -- paired_groups --exact --nocapture | tee test.log
grep -Fq 'test result: ok. 1 passed' test.log
node "$lab/check.mjs"
cmp target/measurements.json "$lab/measurements.json"
