#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Optional online check against an Aggron archive provider.
set -euo pipefail
cd "$(dirname "$0")/.."
tx=0xf11ccb6079c1a4b3d86abe2c574c5db8d2fd3505fdc1d5970b69b31864a4bd1c
mkdir -p target
curl -fsS --retry 2 --max-time 30 -H 'Content-Type: application/json' \
  --data '{"jsonrpc":"2.0","id":1,"method":"get_transaction","params":["'"$tx"'"]}' \
  "${CKB_AGGRON_RPC:-https://testnet.ckb.dev/}" >target/aggron.json
jq -e --arg tx "$tx" --slurpfile output fixtures/aggron-class.json '
  .result.tx_status.status == "committed" and
  .result.transaction.hash == $tx and
  .result.transaction.outputs[1] == $output[0]' target/aggron.json
jq -er '.result.transaction.outputs_data[1] | ltrimstr("0x")' target/aggron.json | xxd -r -p | cmp - fixtures/aggron-class.elf
sha256sum -c scripts/aggron.sha256
