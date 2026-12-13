# Signed deployment on CellScript 0.40

Both modes reconstruct six transactions. Five are committed. The mint attempt still receives exit 14 from the node. Structural admission alone gives no guarantee of a valid mint.

The [new deployment](signed.json) uses [compiler b52e7e278](https://github.com/CellScript-Labs/CellScript/commit/b52e7e27804424cbd42f3ed31f51051c5a4ad73a) and the same pinned SDK and application source as the [control](../admission/). The [comparison](comparison.json) checks 6 transactions. Developer and Architect each admit 6. The comparison checks transaction lengths, per-mode outcomes, compiler effects and ProofPlan counts. The [evidence](evidence.json) and node replay bind the exact packed bytes to this deployment.

| Entry | Previous ELF bytes | Current ELF bytes | Change | ProofPlan records |
| --- | ---: | ---: | ---: | ---: |
| issuer | 16368 | 16368 | 0 | 50 |
| class | 11968 | 11968 | 0 | 92 |
| nft | 16488 | 16416 | -72 | 117 |

Issuer and class keep their ELF lengths despite new hashes. The NFT program shrinks by 72 bytes. Each program has a new data hash. Existing Cells still depend on their original scripts. The measurements cover one corpus and leave general equivalence and execution cost open.

## Reproduce

Use a full Git clone with the [project prerequisites](../../README.md), Node 22.18 or later and Bash. Run `./research/current/replay.sh`. It extracts [the original translation](translation.rev) under `target`, replays the public reference, and stages the new deployment in that directory. The [build helper](current.rs) requires equal ELF bytes from both compiler paths and zero strict issues before VM replay. The final checks reproduce the archived SDK report and test the generated builders. Set `CELLSCRIPT_REPO` and `CKB_SDK_REPO` to absolute checkout paths to reuse local Git objects.
