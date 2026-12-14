# CellScript feedback for Nervina NFT scripts

## Current build

[Compiler e98a6b3c8](compiler.rev) builds the default [signed evidence](docs/SIGNED.md) and the [Developer and Architect replay](research/admission/). The checks compare the library source against the compiler checkout and record its digest.

## Full Script hashes and witness presence · Fixed on 0.40

A helper with a `cell: SourceView` parameter could read a Type byte but `ckb::cell_type_hash(cell)` failed on 3a591203b with a suggestion to use a schema property. The raw view has no schema. [The fix](https://github.com/CellScript-Labs/CellScript/commit/e98a6b3c80d199c7f690f345ae59c722c020971e) keeps the coordinate through both full hash getters. [The sibling check](src/contracts.cell) now uses one predicate for both directions. The same source passes through the data readers. The witness owner search now delegates to [lock_present](src/checked.cell) and retains exit 40 for malformed neighbors or a missing field.

Run `./scripts/check.sh` for [124 pairs](docs/measurements.json). Against the [previous default](https://github.com/CellScript-Labs/cellscript-nft-scripts/tree/41683330b535d29596b17bfe8e122ba910733e42/docs/measurements.json), the issuer, class and NFT peak stacks fell from 6,832, 7,552 and 8,368 bytes to 3,088, 3,936 and 4,096. The three changes were measured together. All three deployment hashes changed.

## Historical studies

The notes below describe [the earlier release of this experiment](https://github.com/CellScript-Labs/cellscript-nft-scripts/tree/41683330b535d29596b17bfe8e122ba910733e42), including its pinned programs, test runs and open questions. The [v16 syntax comparison](research/authoring-v16/) predates the source changes above.

All 3 selected entries retained their ELF and EffectFacts digests. Rebuild the package interface, typed evidence and scheduling sidecars together. See the [pinned comparison and reproduction](research/authoring-v16/README.md). The scheduler now requires instance binding. Preserve the historical compiler pin when replaying earlier evidence.

The [earlier compiler pin](https://github.com/CellScript-Labs/cellscript-nft-scripts/tree/41683330b535d29596b17bfe8e122ba910733e42/compiler.rev) was `1f465296582894c0269e890a6fd05c8f9fc1e1b8` with Rust 1.97.1. Run `./scripts/check.sh` for the [compiler inventory](docs/compiler.json) and [execution ledger](docs/measurements.json).

## Stack depth on sibling groups · Medium · Performance

Inspect `nft/aggron-batch`. The selected NFT group takes 108,591 Rust cycles and 74,267 native cycles. Observed stack grows from 3,632 to 8,368 bytes. Peak stack across each of the three suites is higher in the native arm. These are cross-language measurements. A historical compiler regression has not been established. Compare identical-source builds with frame reuse and inlining controls. Retain the same exits, exact parent binding and transaction-level evidence.

## Direct and inherited CellDep reads · Medium · Tooling

After `cargo run --locked`, inspect `target/artifacts/nft-type.meta.json`. The action’s `ckb_script_group.cell_dep_sources` is empty. Its EffectFacts contain both dependency Lock and Type reads. The private function `approved` has the concrete CellDep 0 runtime accesses. An integrator using only the action group summary can miss the dependency. The compiler driver verifies the resolved provenance and both effects. Document the scope of the direct source list and expose the transitive view prominently in SDK output. The independent checker and VM results agree within their measured scope.

## Witness validation in a Type group · Medium · API design

The first relevant Lock input can precede the current Type group. The protocol distinguishes absent lock bytes, present empty bytes and malformed optional fields. Reproduce with `same-lock-first`, `same-lock-last`, `some-empty` and `malformed-output-len`. The raw source API handles all cases but this implementation performs offset and length checks in `bytes_opt` and `lock_present`. A reusable strict Molecule view preserving presence and caller-selected rejection behavior could reduce duplicated work. Retain untyped transport for other slots.

## Deployment coupling · High · Interoperability constraint

Compare `aggron-mint` with `data2-parent`. Both implementations return 0 with the original class and 14 with an independently deployed class. The reference hardcodes an Aggron Type hash. This is an upstream identity constraint. An integration tool should show the required dependency identity before proposing a recipe. Keep the same check in the executable. Any new class binding requires explicit protocol and deployment review.

## Structural admission and execution · High · Integration guidance

The [research ledger](https://github.com/CellScript-Labs/cellscript-nft-scripts/tree/41683330b535d29596b17bfe8e122ba910733e42/research/admission/evidence.json) at compiler `c4a998a8` includes a 722-byte signed transaction with class and NFT Type groups. Both modes materialize the exact transaction. Their groups explicitly say `not-executed`. The node and the independent VM reject the parent identity with 14. Reproduce using [the runner](research/admission/README.md). This is the declared boundary of structural checking. Make a separate VM result conspicuous in SDK examples and wallet previews whenever business rules read raw Cells.

## Compiler identity and host dependency · Low · Build guidance

All three research ELFs differ from their public counterparts. The first issuer comparison yielded 16,608 public bytes and 16,368 research bytes. Reusing the original signatures or deployment descriptors would bind different scripts. The experiment uses separate deployments and checks the byte identity before materialization. Preserve the complete compiler and entry selection in migration manifests.

Building the signed runner with its locked dependencies on `1f465296` also triggers a deprecation warning at `src/cli/commands.rs:1402` for `digest.as_slice()`. Use a slice reference in the CLI and include downstream host builds in the supported dependency matrix. The warning does not affect the VM verdicts.

## 0.40 deployment identity · high migration impact

Run [the signed replay](research/current/) on `b52e7e278` and compare with `c4a998a8`. The original signed archive binds a different executable. Keeping that check requires deploying the changed code and signing again. Issuer and class keep their ELF lengths despite new hashes. The NFT program shrinks by 72 bytes. Both modes reconstruct six transactions. Five are committed. The mint attempt still receives exit 14 from the node. Structural admission alone gives no guarantee of a valid mint. Retain the original code references for existing Cells and compare hashes during deployment review.

## Witness presence in the checked byte module

[The VM comparison](research/witness-presence/README.md) at compiler
3e70e3d45 replaces the manual WitnessArgs code with one imported predicate.
All 124 exit codes and measured stacks agree with the earlier source.
The NFT artifact grew by eight bytes and 22 cases cost two additional
cycles each. The per-case zero overhead target remains open. All three
Script hashes changed and the signed references retain their original pins.

The [shared prefix recheck](research/witness-presence/prefix/README.md)
adds two to six cycles per case and 16 stack bytes over this predicate.

## Frozen source and SDK replay at 48f9aa41b

The [dual-mode replay](research/dual-sdk/) fixes each package to
the same source closure as the signed artifact. A lock for the earlier
source failed with E2610. Regenerating the dependency-free locks once
and verifying the resulting ELF and metadata in both modes allows
reproduction without changing the earlier evidence.

## Nested presence checks at 96c563732

An imported Boolean presence check introduced a redundant copy when
its final expression called another helper with several returns.
Sharing the fresh join slot removed the extra stack allocation.
The [124-pair replay](research/tail-return/) and two fixed-parent
series separate intrinsic cost from the effect of a changed class
code hash on an early rejection.
