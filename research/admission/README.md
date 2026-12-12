# Developer and Architect replay

This separate study uses [compiler c4a998a8](compiler.rev), [a pinned SDK](sdk.rev) and the original [CellScript source](../../src/contracts.cell). It produced three different ELFs from the public build. The [dedicated signed deployment](signed.json) keeps those identities, owner signatures and outpoints separate. Its deployment and all five issuer and class operations committed on a disposable integration node. Seven negative controls failed as expected.

| Type | Public ELF bytes | Research ELF bytes | Strict ProofPlan records, public → research | Context reads |
| --- | ---: | ---: | ---: | ---: |
| Issuer | 16,608 | 16,368 | 48 → 50 | 15 |
| Class | 12,200 | 11,968 | 103 → 92 | 13 |
| NFT | 16,752 | 16,488 | 121 → 117 | 16 |

All three retain identical EffectFacts and zero strict issues. Counts reflect the selected builds and metadata schemas. The [public build](../../src/main.rs) selects the entry from a file. The [research build](src/main.rs) compiles a locked package. No single compiler optimization is credited with the difference.

## Structural and runtime checks

Both modes reconstitute all six signed transaction byte strings and check the named Recipe projections. Developer uses freshly compiled immutable modules. Architect checks the metadata, lowering record, source map and ELF independently. Both models bind the network, physical cells, prior outpoints, shared read roles, code dependencies, zero fee and complete Lock field. They reject changed signature bytes under an old commitment, reordered dependencies, an incorrect Recipe script identity and mixed assurance identities. [Generated SDK checks](check.mjs) confirm that all six builders encode zero entry bytes and preserve the 65-byte Lock signatures.

| Step | Native Type groups | Bytes | Result on CKB |
| --- | --- | ---: | --- |
| Create | Issuer | 472 | Committed |
| Register | Issuer and class | 714 | Committed |
| Revise | Class | 484 | Committed |
| Retire | Class | 388 | Committed |
| Increment | Issuer | 472 | Committed |
| Mint control | Class and NFT | 722 | Rejected with 14 |

**The last row is a negative control.** The [evidence](evidence.json) explicitly records group execution as `not-executed` in both modes. Both can reconstruct a validly signed transaction whose local class violates the NFT program’s fixed historical class requirement. The [offline VM test](../../node/src/receipts.rs) independently replays the signed control and tests a successful mint with the [actual external class](../../fixtures/README.md). No structural admission is counted as a runtime success.

## Run

Use Rust 1.97.1, Node.js with built-in TypeScript support (tested with 26.13.1), a checkout containing the compiler research commit, and the pinned ckb-sdk-rust checkout. The development commit may be unavailable from a public clone. This replay is separate from the public compiler CI.

```sh
research/admission/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
CKB_BIN=/path/to/ckb research/admission/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust --fresh
```

The script archives the pinned compiler inputs, runs the public signed check, compares the rebuilt ledger and checks all SDKs and signed VM evidence. The optional final step also runs a new disposable node and verifies the resulting transactions. New histories do not replace the reviewed evidence or the source pins. The replay adapts the [iCKB study](https://github.com/CellScript-Labs/cellscript-ickb/tree/main/research/logic-admission) under MIT.
