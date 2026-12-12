# Aggron class code Cell

[The Nervina deployment record](https://github.com/nervina-labs/ckb-nft-scripts/wiki/Aggron-Testnet-deployment) identifies output 1 of transaction `0xf11ccb6079c1a4b3d86abe2c574c5db8d2fd3505fdc1d5970b69b31864a4bd1c` and [deployment source](https://github.com/nervina-labs/ckb-nft-scripts/tree/d0a844def34df6b05b7b8e260a6225a477f1bf39). Its license is [MIT, copyright 2021 Nervina Labs](../licenses/Nervina-MIT).

The checked-in JSON is `outputs[1]` and the 25,536-byte ELF is the decoded `outputs_data[1]` of that transaction. The read-only testnet response reported block `0xb2c6dea87824d5b81d155243e702ddd89c0e3e03c321d19223d550a244f45647`. The ELF SHA-256 is `9d05ab68ce9ef39088038f4fe427296361ac2a728eb1bc2521c93e0f4bfe5f79`.

The test reconstructs the code Cell from the original output, outpoint and data. It computes the Type hash and requires `095b8c0b4e51a45f953acd1fcd1e39489f2675b4bc94e7af27bb38958790e3fc`, which the selected [NFT helper](https://github.com/nervina-labs/ckb-nft-scripts/blob/88caddde5489ce019fab3e5f811eb4f869d7f139/contracts/script-utils/src/helper.rs) embeds. The [Lina deployment record](https://github.com/nervina-labs/ckb-nft-scripts/wiki/Lina-Mainnet-deployment) specifies a different class hash.

Run `./scripts/verify-aggron.sh` with curl, jq and xxd to compare both files to an archival `get_transaction` response. Set `CKB_AGGRON_RPC` to a trusted Aggron endpoint to check an independent provider. The default is `https://testnet.ckb.dev/`. This checks historical deployment content. No transaction is submitted and the check makes no current liveness claim.
