# Nervina NFT scripts in CellScript

The default v17 Types use named errors throughout issuer, class and token validation. Batch allocation checks the count before reporting an out-of-order ID. The [paired measurements](docs/VERIFICATION.md) and [signed transactions](docs/SIGNED.md) cover the current compiler pin.

[Earlier signed replay on 0.40](research/checked-v17/) covers 3 entries and 247 proof records in each admission mode. Both modes passed 30 generated SDK tests. The report identifies the programs exercised on a fresh local chain.

**[Signed v16 deployment](research/admission/)** · Both verification modes reproduce the deployed issuer, class and NFT programs. The node committed five native operations and rejected the reconstructed mint with exit 14.

An independent research implementation of [Nervina Labs’ CKB NFT scripts](https://github.com/nervina-labs/ckb-nft-scripts/tree/88caddde5489ce019fab3e5f811eb4f869d7f139), by Dylan Duan and contributors. The Rust reference is `88caddde`, version 0.4.0. The [original license](licenses/Nervina-MIT) and [new code license](LICENSE) are MIT.

The three [CellScript actions](src/contracts.cell) implement the issuer, class and NFT Type scripts. Both builds pass all **71 unchanged upstream tests**. A separate comparison runs **124 pairs** in CKB-VM. All agree on the expected accept or reject decision and selected Type exit code. This evidence covers specific transactions. Production replacement requires separate review.

## Maintainer Invitation

We warmly invite the original authors and maintainers to claim this implementation, contribute to its development, or take over its long-term maintenance. Should the original team wish to adopt the project, we would be happy to arrange maintainer access, hand over maintenance responsibilities and, where mutually agreed, transfer the repository to their preferred GitHub organisation.

We would also be happy to continue supporting the implementation through improvements to CellScript, its compiler and associated developer tools.

Until such an arrangement is established, this repository remains an independent research implementation. It does not imply endorsement by or affiliation with the original protocol team.

## Using the contracts

| Action | Type arguments | Main rule |
| --- | --- | --- |
| `issuer` | 20-byte creation ID | Bind creation to the first input and absolute output index. Keep both counts monotonic. |
| `class` | Issuer Type hash prefix and 4-byte ID | Allocate consecutive classes, respect the supply limit and preserve the immutable fields. |
| `nft` | Class arguments and 4-byte ID | Allocate consecutive NFTs and enforce claim, lock, transfer, metadata and destruction policies. |

Each action produces its own ELF. The on-chain scripts inspect the transaction and need no additional entry witness. For updates and destruction, the first input in the relevant Lock group must have a valid `WitnessArgs` with a present lock field. The spending Lock authenticates the transaction.

**Deployment matters.** The upstream NFT program binds to an Aggron class Type hash. A new Data2 NFT can mint with that [existing class](fixtures/README.md) in the local VM. A fresh Data2 class has a different identity and causes the NFT group to return 14. A deployment that changes this dependency needs an explicit new binding and separate validation. The project makes no claim about spending existing assets with a replacement Type.

## Signed interoperability

The [signed node experiment](docs/SIGNED.md) committed ten issuer and class operations across both builds. The signed NFT mint with a fresh Data2 parent fails with 14. An isolated signed VM test succeeds with the original Aggron code Cell. The separate [Developer and Architect replay](research/admission/README.md) reconstructs five committed transactions and that rejection control under its own compiler and deployment identities.

## Reproduce

Use x86-64 Linux, Node 22.18 or later, rustup, Git, Bash, GNU coreutils, a C/C++ build toolchain, make, Perl, curl, xz, tar, jq and pkg-config. The initial build downloads pinned inputs. The runner checks the archived Aggron fixture locally.

```sh
rustup toolchain install 1.97.1 --profile minimal --component rustfmt,clippy
./scripts/check.sh
./research/admission/replay.sh
CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --locked --all-targets -- -D warnings
```

The scripts pin and verify sources under `.deps/`. New measurements go under `target/`. The comparison fails when results differ from the checked-in evidence. See [method and findings](docs/VERIFICATION.md), [compiler evidence](docs/compiler.json), [upstream test names](docs/upstream.txt), [paired observations](docs/measurements.json), [CellScript feedback](CELLSCRIPT_FEEDBACK.md) and [attribution](NOTICE.md).
