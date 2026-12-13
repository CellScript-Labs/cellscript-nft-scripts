# Signed transactions under both SDK modes

The three entries cover five committed transactions and one
722-byte mint rejected with exit 14. Both modes reconstruct all
six transactions, including the rejected mint. Admission verifies
the selected artifacts and bytes. Only the execution receipt
establishes the failure of that mint.

[Developer and Architect results](evidence.json) use the same
[compiler revision](compiler.rev) for both direct and frozen builds.
Developer mode uses the locked source. Architect mode checks the ELF,
metadata, lowering record and source map independently. For each admitted
case the driver checks the complete signed transaction after Recipe
projection. External execution is outside the admission check.

## Reproduce

Use Node 22.18 or newer and the pinned Rust toolchain.
Set `CELLC` to an absolute path built at [compiler.rev](compiler.rev).
The arguments are local Git clones with that commit and the
[pinned CKB SDK](../admission/sdk.rev).

```sh
research/dual-sdk/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

The script extracts [source.rev](source.rev) in a temporary directory.
It checks the [signed receipts](../authoring-v16/signed/), stages
dependency-free package locks regenerated with `cellc lock` and runs
the [Rust driver](../admission/src/main.rs) against that archive.
[The binding check](binding.mjs) compares each selected ELF, ProofPlan
and EffectFacts digest with the [entry manifest](../authoring-v16/entries.json).
It runs the generated tests directly against each TypeScript builder
and requires the whole report to match. The replay uses saved signatures
and does not submit transactions.
