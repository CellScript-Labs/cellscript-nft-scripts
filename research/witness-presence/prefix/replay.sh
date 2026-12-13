#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
base=${PRESENCE_LAB:-$(cd "$lab/.." && pwd)}
export SOURCE_REPO=${SOURCE_REPO:-$(cd "$base/../.." && pwd)}
stage=$(mktemp -d "${TMPDIR:-/tmp}/nft-prefix.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
cp "$base"/{source.rev,measure.patch,checked.cell,compile.mjs,replay.sh} "$stage/"
cp "$lab"/{compiler.rev,check.mjs,measurements.json} "$stage/"
cp "$base/measurements.json" "$stage/previous.json"
cd "$stage"
git apply --unidiff-zero --whitespace=error-all "$lab/checked.patch"
./replay.sh
