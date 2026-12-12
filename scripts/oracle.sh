#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
./scripts/prepare.sh
./scripts/zig.sh
old=$(cat .deps/nft/rust-toolchain)
[[ "$old" == nightly-2021-12-25 ]]
arch=riscv64imac-unknown-none-elf
base="$PWD/target/oracle"
mkdir -p "$base"/{home,reference/build/release,translated/build/release,reference/tests,translated/tests}

# Current Cargo handles the registry. The historical compiler sees only
# vendored sources checked against the upstream lock file.
CARGO_TARGET_DIR="$PWD/target/host" cargo build --locked --manifest-path tools/openssl-host/Cargo.toml
export OPENSSL_DIR="$(cat tools/openssl-host/prefix)" OPENSSL_STATIC=1
cargo +1.97.1 vendor --locked --versioned-dirs --manifest-path .deps/nft/Cargo.toml "$base/vendor" \
    > "$base/home/config.toml"
export CARGO_HOME="$base/home" CARGO_TARGET_DIR="$base/cargo" RUSTUP_HOME="$PWD/target/rustup"
if ! rustup target list --toolchain "$old" --installed 2>/dev/null | grep -Fxq "$arch"; then
  rustup toolchain install "$old" --profile minimal --target "$arch" --no-self-update
fi
export RUSTUP_TOOLCHAIN="$old"
export TARGET_CC="$PWD/scripts/riscv-clang" TARGET_AR="$PWD/scripts/riscv-ar"
export TARGET_CFLAGS="-DCKB_DECLARATION_ONLY -I$base/vendor/ckb-std-0.9.0/dl-c-impl/ckb-c-stdlib/libc"
export ZIG_GLOBAL_CACHE_DIR="$PWD/target/zig-cache"
RUSTFLAGS="-C strip=symbols --remap-path-prefix=$PWD=/nft" cargo build \
    --locked --offline --release --manifest-path .deps/nft/Cargo.toml --target "$arch" \
    -p issuer-type -p class-type -p nft-type
cargo test --locked --offline --lib --no-run -p tests --manifest-path .deps/nft/Cargo.toml \
    --message-format=json > "$base/tests.jsonl"
suite=$(jq -r 'select(.reason=="compiler-artifact" and .target.name=="tests" and .executable!=null)|.executable' "$base/tests.jsonl")
[[ -x "$suite" ]]
for name in issuer-type class-type nft-type; do
  cp "$CARGO_TARGET_DIR/$arch/release/$name" "$base/reference/build/release/"
  cp "target/artifacts/$name" "$base/translated/build/release/"
done
sha256sum -c scripts/upstream.sha256
for arm in reference translated; do
  (cd "$base/$arm/tests"; CAPSULE_TEST_ENV=release "$suite" --test-threads=1) | tee "$base/$arm.log"
  grep -Fq 'test result: ok. 71 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out' "$base/$arm.log"
  grep '^test .*::' "$base/$arm.log" | LC_ALL=C sort > "$base/$arm.txt"
  cmp docs/upstream.txt "$base/$arm.txt"
done
