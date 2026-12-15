# Signed issuer and class lifecycle

A disposable CKB 0.207.0 node built from [f7fa4436](https://github.com/nervosnetwork/ckb/tree/f7fa4436737756f97a24e254f22c13a36316ecea) committed **two deployments and ten signed operations** on the integration chain. Each arm deploys the three Data2 programs, creates an issuer, registers a class, updates its renderer while changing owner, retires the class and increments the issuer's set count.

| Operation | Rust cycles | Public CellScript cycles |
| --- | ---: | ---: |
| Create issuer | 1,774,864 | 1,741,888 |
| Increment issuer and register class | 1,860,808 | 1,759,729 |
| Transfer class and change renderer | 1,747,301 | 1,763,610 |
| New owner retires unused class | 1,784,460 | 1,718,293 |
| Increment issuer set counter | 1,763,670 | 1,739,390 |

These are [recorded whole-transaction dry-run cycles](signed.json), independently matched by local VM replay. They include signature verification. Fresh runs generate different keys, signatures, hashes and cycle totals. The [paired ledger](measurements.json) isolates the program costs.

## What was checked

The [node runner](../node/src/main.rs) creates ephemeral secp256k1 keys in memory. It uses the integration chain’s unlocked funding for the initial code Cells. Each subsequent transaction has one signed input and one 85-byte WitnessArgs. It calls the normal transaction submission RPC, waits for commitment, checks the witnesses, confirms the outputs and checks that the consumed inputs are no longer live. Only public data is retained. The three deployment payloads are omitted from each receipt and restored from the digest-pinned ELFs for verification.

All seven controls per arm are dry runs. The missing issuer signature and the previous owner's signature fail in the system Lock with codes −2 and −31. Signed Type controls reject a wrong issuer index (7), a skipped class ID (18), a renamed class (16), local NFT minting (14), and destruction of an issuer with a nonzero class count (10). The node never receives these controls for commitment.

The [offline checker](../node/src/receipts.rs) rebuilds the pinned genesis, restores the deployments, checks the stored block transaction roots, verifies parent links and deployment identities, and executes the business transactions and rejection controls using the genesis secp256k1 code. It verifies the recorded block contents locally. It does not establish chain finality or revalidate the mining of deployment funds.

## Historical class interaction

An isolated signed VM test uses the [original Aggron class ELF and outpoint](../fixtures/README.md), a synthetic pre-existing class input and the NFT code from the corresponding deployment. It signs a mint, a transfer with claim, and destruction by the recipient. The same test rejects an incorrect configuration (22) and a burn signed by the previous owner (−31). These tests generate fresh keys each time. They run on each arm, including the optional research build.

The local node cannot create the exact Aggron Type ID through a fresh Data2 deployment. Its signed mint fails with 14 even after the two metadata modes reconstruct all bytes in the [research replay](../research/admission/README.md). This distinguishes VM execution with the historical dependency from a deployment on a new chain.

## Reproduce

```sh
./scripts/signed.sh
CKB_BIN=/path/to/ckb ./scripts/signed.sh --fresh
```

The first command checks the archived public history and the isolated signed test. The second additionally starts its own node and verifies a fresh history under `target/devnet.*/signed.json`. Use the binary built from [the CKB pin](../node/ckb.rev), for example by running `cargo +1.95.0 build --locked --bin ckb` in the pinned CKB checkout with its build prerequisites installed. No wallet, public deployment or remote transaction endpoint is involved.
