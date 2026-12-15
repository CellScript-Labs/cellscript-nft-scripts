# Verification and deployment identity

## What changed

The [original project](https://github.com/nervina-labs/ckb-nft-scripts) implements the [multi-purpose NFT draft](https://talk.nervos.org/t/rfc-multi-purpose-nft-draft-spec/5434). The executable reference is [88caddde](https://github.com/nervina-labs/ckb-nft-scripts/tree/88caddde5489ce019fab3e5f811eb4f869d7f139). Its [extension tests](https://github.com/nervina-labs/ckb-nft-scripts/commit/7acdc5a79dc86e3d2c0154b7b1352d1674ecd018), [Lock witness requirement](https://github.com/nervina-labs/ckb-nft-scripts/commit/21d6e705851d46118af33db4ff1aecc9a4216766) and [Capsule migration](https://github.com/nervina-labs/ckb-nft-scripts/commit/8a4c62c812784820f9162d5abbe988c30257e71a) help explain the selected behavior. Deployment on Aggron used an [earlier revision](../fixtures/README.md).

The native source has 461 lines including comments and blanks, three actions and 25 private functions and one shared 389-line [byte library](../src/checked.cell). The upstream contract tree has 1,035 lines across 13 Rust files, excluding host tests and dependencies. Count using `wc -l src/contracts.cell .deps/nft/contracts/*/src/*.rs`. These counts describe maintenance surface. They include Rust entry boilerplate and omit the native build harness. CellScript shares the big-endian and family helpers and explicitly parses the dynamic fields. Native packed hashing replaces the issuer’s Rust and C BLAKE2b call.

## Behavior under test

- **Issuer** uses the first 20 bytes of the personalized CKB hash over the first packed input and little-endian output index. Creation requires zero counters. Updates preserve both lower bounds. Destroying a used issuer fails. The info length is a lower bound on stored bytes.
- **Class and NFT** group siblings by code hash, hash type, exact argument width and common parent prefix. The action depends on sibling counts. Data and the witness owner come from the first cell in the current exact Type group. Minting checks the parent counter delta and output IDs in transaction order. Deferred order reporting preserves the count error when both conditions fail.
- **Class** treats total zero as unlimited. Issuance cannot decrease. Total, policy, name and description are immutable. A renderer field is mandatory and mutable. Trailing bytes are accepted. The issuer Type hash prefix identifies the parent independently of its code deployment.
- **NFT** checks eight characteristic bytes, a configuration byte and the low two state bits. Transfer and destruction consult the input state. When configuration bit 2 is clear the extension is append-only, with additional restrictions while locked. When set, the pinned code accepts equal-length replacement even while locked. Tests preserve this behavior. No new policy is inferred from the name of a configuration bit.
- **Approval** compares absolute input 0 with CellDep 0. Their Locks must match and the dependency must have the issuer hash prefix or the exact pinned class script. Authorization relaxes claim and lock transitions. The transfer and characteristic checks still apply. Approved destruction precedes input NFT data parsing. All updates and burns first require a present Lock field at the first matching Lock input.
- **Witnesses** are read in place. The shared helper checks the three Molecule offsets, total length and each optional byte-vector length. An absent field and a present empty field differ. A 4,097-byte Lock field, raw extra slots, unrelated first inputs, shared Lock groups, malformed offsets and optional-field lengths have explicit controls. A witness alone never proves a valid signature.

## Two comparisons

`./scripts/oracle.sh` uses Rust nightly 2021-12-25, upstream Cargo.lock, `ckb-std 0.9.0`, release settings and stripped symbols. Cargo 1.97.1 vendors the checked sources before the old offline build. Zig 0.14.1 supplies the RISC-V C and archive tools with the vendored CKB libc declarations. The host helper supplies OpenSSL 3.6.3 for the vintage dependency graph. The same upstream test executable loads each set of three ELFs from separate release slots. All [71 tests](upstream.txt) pass on each set. Upstream assertions may allow several codes. This suite lacks a positive NFT mint with the deployed class.

The independent [paired test](../tests/paired.rs) runs on `ckb-testtool 1.1.1` and `ckb-vm 0.24.14`, using a 100 million cycle limit. Each arm deploys the rebuilt issuer, class and NFT ELFs with Data2. Parent-derived arguments change with the deployment. The NFT mint cases use the [exact Aggron class code Cell](../fixtures/README.md) as a Type dependency. A negative control substitutes the fresh Data2 class. Fixture inputs are synthetic, with the testtool always-success Lock. These transactions exercise script groups without network submission, transaction fee policy or wallet authorization.

Each row checks the expected selected Type exit and the transaction-wide script verification decision. A rejected whole transaction can stop at another group. Each group’s ordinary verifier and instruction-stepped replay must agree on exit and cycles, and its ELF digest must match. The ledger retains the serialized transaction digest including witness bytes, complete-transaction cycles for successful verification, script hash, group cycles, exit and memory measurements. Group totals exclude the other groups. The aggregate weights every selected test once.

| Selected Type | Accepted / rejected | Group cycles, Rust → CellScript | ELF bytes | Peak stack bytes | Peak touched guest bytes |
| --- | --- | --- | --- | --- | --- |
| Issuer | 6 / 17 | 1,254,825 → 415,502 | 25,032 → 15,952 | 4,304 → 2,576 | 573,440 → 24,576 |
| Class | 9 / 18 | 1,850,750 → 841,224 | 21,760 → 11,280 | 4,464 → 3,392 | 573,440 → 20,480 |
| NFT | 26 / 48 | 5,918,529 → 2,348,399 | 23,392 → 15,232 | 4,512 → 3,232 | 573,440 → 24,576 |

The [124 pairs](measurements.json) agree on 41 acceptances and 83 rejections, including exits 4 through 40. Selected cycles sum to 9,024,104 and 3,605,125. These results depend on the test mix, build settings and stripped binaries. Guest memory measures distinct touched pages. Stack measures entry SP minus minimum observed SP. Neither measures host RSS. With a 20-byte Lock argument and no Type on each of the three code Cells, the illustrative occupied capacity is ELF length plus 61 CKB per Cell. That gives 70,367 CKB for Rust and 42,647 CKB for CellScript, excluding fees and the existing class.

## Compiler evidence

The [driver](../src/main.rs) selects one action per ELF, denies fail-closed placeholders, calls program validation, checks strict metadata and passes the artifact, source map, lowering record and metadata through the standalone checker. [The inventory](compiler.json) has 63, 123 and 177 ProofPlan records with zero strict issues. It compares action and typed-entry EffectFacts and verifies transitive witness, input and output reads, issuer input identity fields and NFT dependency accesses. The raw transaction checks imply no automatic lifecycle or process operations. Zero strict issues do not establish monotonic counters, batch allocation, authorization or preservation across arbitrary inputs.

These experiments establish sampled execution and artifact consistency. A mainnet deployment, an upgrade path for existing Cells, unbounded batch or data costs, and full semantic equivalence remain outside the evidence.

## Clean-build correction

The initial [CI run](https://github.com/CellScript-Labs/cellscript-nft-scripts/actions/runs/49030846465) failed all three upstream ELF digests. A global `CKB_DECLARATION_ONLY` flag intended for the BLAKE2b C translation unit had also disabled the CKB libc definitions in clean builds. A cached ckb-std object had retained them in the measured build. Two clean builds at different absolute paths reproduced the mismatch. [The correction](https://github.com/CellScript-Labs/cellscript-nft-scripts/commit/1863d5cfaf322441b1271616c8cdb7829522212e) scopes that flag to the BLAKE2b source and isolates the corrected build directory. Both paths reproduced every baseline byte. The expected hashes, cost ledger and Rust sources stayed unchanged.
