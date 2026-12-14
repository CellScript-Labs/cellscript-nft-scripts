#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Signed experiments bind exact source trees, compiler versions and receipts.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
study=admission
pin=$(cat "$root/research/admission/translation.rev")
mkdir -p "$root/target"
work=$(mktemp -d "$root/target/$study.XXXXXXXX")
echo "Replaying $pin in $work"
git -C "$root" archive "$pin" | tar -xf - -C "$work"
cd "$work"
"$root/scripts/study-deps.sh" "$root"
exec ./research/admission/replay.sh "$@"
