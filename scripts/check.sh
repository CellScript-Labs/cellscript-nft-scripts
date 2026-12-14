#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
./scripts/prepare.sh
sha256sum -c scripts/aggron.sha256
cmp .deps/nft/LICENSE licenses/Nervina-MIT
cmp .deps/cellscript/LICENSE-MIT licenses/CellScript-MIT
cmp src/checked.cell .deps/cellscript/examples/checked-bytes/checked.cell
cargo fmt --check
cargo fmt --manifest-path tools/openssl-host/Cargo.toml --check
cargo run --locked
cmp docs/compiler.json target/compiler.json
./scripts/oracle.sh
cargo test --locked --test paired -- --test-threads=1
cmp docs/measurements.json target/measurements.json
