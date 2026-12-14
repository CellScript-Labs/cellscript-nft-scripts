# Developer and Architect replay

The [compiler](compiler.rev) and [SDK](sdk.rev) reproduce the [signed deployment](../../docs/signed.json). Both package modes must produce the exact bytes in the file-based build and the deployed code Cells. The evidence includes the shared byte library digest.

| Type | Public ELF bytes | Package ELF bytes | Strict ProofPlan records, public → package | Context reads |
| --- | ---: | ---: | ---: | ---: |
| Issuer | 16,416 | 16,416 | 45 → 45 | 15 |
| Class | 11,384 | 11,384 | 81 → 81 | 13 |
| NFT | 15,136 | 15,136 | 121 → 121 | 16 |

All three retain identical EffectFacts and zero strict issues. Counts reflect the selected builds and metadata schemas. The [public build](../../src/main.rs) selects the entry from a file. The [research build](src/main.rs) compiles a locked package.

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

Use Rust 1.97.1 and Node 22.18 or later from the project root.

```sh
./scripts/check.sh
./research/admission/replay.sh
```

The script checks both dependency revisions, replays the signed history offline, rebuilds both SDKs per Type and compares the entire evidence file. For a new local node deployment see [the signed run instructions](../../docs/SIGNED.md).

The [earlier admission study](https://github.com/CellScript-Labs/cellscript-nft-scripts/tree/41683330b535d29596b17bfe8e122ba910733e42/research/admission) and the [separately pinned 0.40 trial](../current/) retain their own sources, ledgers and receipts. Use a full Git clone to reproduce those studies. The [earlier development receipt](signed.json) belongs to that archived study.

For the pre-migration experiment alone, run `./scripts/pinned-study.sh /absolute/path/to/CellScript /absolute/path/to/ckb-sdk-rust` with the old compiler object available. It extracts [the original project](translation.rev) in a separate directory.
