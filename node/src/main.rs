// SPDX-License-Identifier: MIT
//! Disposable, local-only replay. Never opens a wallet or a remote RPC endpoint.
use anyhow::{Context, Result, bail, ensure};
use cellscript_tools::ckb_devnet::*;
use ckb_types::{bytes::Bytes, packed, prelude::*};
use secp256k1::{Message, Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};

fn user(secp_hash: &Value) -> Result<(SecretKey, Value)> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    let key = SecretKey::from_byte_array(&bytes)?;
    let pk = key.public_key(&Secp256k1::new()).serialize();
    let lock = json!({"code_hash":secp_hash,"hash_type":"data","args":hex0x(&ckb_hash(&pk)[..20])});
    Ok((key, lock))
}

// Every input in this harness belongs to one secp group. Cover that group
// and all extra witnesses.
fn sign(tx: &mut Value, key: &SecretKey) -> Result<()> {
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    ensure!(!rpc.inputs.is_empty() && rpc.witnesses.len() >= rpc.inputs.len());
    let packed: packed::Transaction = rpc.into();
    let raw = packed.witnesses().get(0).context("first witness")?.raw_data();
    let args = if raw.is_empty() { packed::WitnessArgs::default() } else { packed::WitnessArgs::from_slice(&raw)? };
    let sealed =
        |bytes: &[u8]| args.clone().as_builder().lock(Some(Bytes::copy_from_slice(bytes)).pack()).build().as_bytes();
    let mut preimage = packed.calc_tx_hash().as_slice().to_vec();
    for (i, w) in packed.witnesses().into_iter().enumerate() {
        let field = if i == 0 { sealed(&[0; 65]) } else { w.raw_data() };
        preimage.extend((field.len() as u64).to_le_bytes());
        preimage.extend(field);
    }
    let message = Message::from_digest(ckb_hash(&preimage));
    let (id, bytes) = Secp256k1::new().sign_ecdsa_recoverable(&message, key).serialize_compact();
    let mut sig = bytes.to_vec();
    sig.push(i32::from(id) as u8);
    tx["witnesses"][0] = json!(hex0x(&sealed(&sig)));
    Ok(())
}

fn output(capacity: u64, lock: &Value) -> Value {
    json!({"capacity":format!("0x{capacity:x}"), "lock":lock,"type":null})
}

fn input(tx: &Value, index: u64) -> Value {
    json!({"tx_hash":tx["tx_hash"],"index":index})
}

fn commit(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let dry = net.dry_run(tx).with_context(|| format!("dry run {label}"))?;
    ensure!(dry["cycles"].is_string(), "missing cycles {dry}");
    net.wait_tx_pool_tip(label)?;
    let hash = net.rpc("send_transaction", vec![tx.clone()]).with_context(|| format!("submit {label}"))?;
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(hash == hex0x(packed.calc_tx_hash().as_slice()), "transaction hash mismatch");
    for _ in 0..80 {
        let status = net.rpc("get_transaction", vec![hash.clone()])?;
        let state = &status["tx_status"];
        ensure!(state["status"] != "rejected", "{label}: {state}");
        if state["status"] == "committed" {
            net.wait_tx_pool_tip(label)?;
            ensure!(status["transaction"]["witnesses"] == tx["witnesses"], "committed witnesses differ");
            let hash = hash.as_str().context("transaction hash")?;
            for (i, expected) in tx["outputs"].as_array().context("outputs")?.iter().enumerate() {
                let live = net.wait_live_cell(hash, i as u64)?;
                ensure!(live["cell"]["output"] == *expected);
                ensure!(live["cell"]["data"]["content"] == tx["outputs_data"][i]);
            }
            for inp in tx["inputs"].as_array().context("inputs")? {
                let prev = net.rpc("get_live_cell", vec![inp["previous_output"].clone(), json!(false)])?;
                ensure!(prev["status"] != "live");
            }
            eprintln!("{label}: {hash} {}", dry["cycles"]);
            return Ok(json!({"tx_hash":hash, "status":state, "cycles":dry["cycles"], "tx":tx}));
        }
        net.rpc("generate_block", vec![])?;
        thread::sleep(Duration::from_millis(60));
    }
    bail!("{label} did not commit")
}

fn script(s: &Value) -> Result<packed::Script> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Script>(s.clone())?.into())
}

fn creation_id(tx_hash: &str, previous_index: u64, output_index: u64) -> Result<[u8; 32]> {
    let prev: packed::OutPoint =
        serde_json::from_value::<ckb_jsonrpc_types::OutPoint>(out_point(tx_hash, previous_index))?.into();
    let first = packed::CellInput::new_builder().previous_output(prev).build();
    Ok(ckb_hash(&[first.as_slice(), &output_index.to_le_bytes()].concat()))
}

fn record(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let mut receipt = commit(net, tx, label)?;
    let block = net.get_block(receipt["status"]["block_hash"].as_str().context("block hash")?)?;
    let txs = block["transactions"].as_array().context("block transactions")?;
    ensure!(txs.len() == 2 && txs[1]["hash"] == receipt["tx_hash"]);
    receipt["header"] = block["header"].clone();
    receipt["cellbase"] = txs[0].clone();
    Ok(receipt)
}

fn typed(capacity: u64, lock: &Value, ty: &Value) -> Value {
    let mut out = output(capacity, lock);
    out["type"] = ty.clone();
    out
}

fn run(net: &mut CkbDevnet, genesis: &Value, dir: &str) -> Result<Value> {
    let base = &genesis["transactions"][0];
    let first = base["hash"].as_str().context("genesis cellbase")?;
    let groups = genesis["transactions"][1]["hash"].as_str().context("system groups")?;
    let secp = ckb_hash_hex(&decode_hex(base["outputs_data"][1].as_str().context("secp")?)?);
    let (alice_key, alice) = user(&json!(secp))?;
    let (bob_key, bob) = user(&json!(secp))?;
    ensure!(alice != bob);
    let codes = ["issuer", "class", "nft"]
        .map(|name| fs::read(format!("{dir}/{name}-type")))
        .into_iter()
        .collect::<std::io::Result<Vec<_>>>()?;
    let hashes = codes.iter().map(|v| ckb_hash_hex(v)).collect::<Vec<_>>();
    let code_caps = codes.iter().map(|v| (v.len() as u64 + 100) * SHANNONS).collect::<Vec<_>>();
    let cost = code_caps.iter().sum::<u64>();
    let funding = net.collect_spendable(cost + 5_000 * SHANNONS)?;
    let funded = funding["total_capacity"].as_u64().context("total")? - cost;
    let mut outputs = code_caps.iter().map(|n| output(*n, &always_success_lock("0x"))).collect::<Vec<_>>();
    let mut blobs = codes.iter().map(|v| hex0x(v)).collect::<Vec<_>>();
    outputs.push(output(funded, &alice));
    blobs.push("0x".into());
    let setup = transaction(
        funding_cells(&funding),
        outputs,
        blobs,
        vec![always_success_dep(first)],
        vec!["0x".into(); funding_cells(&funding).len()],
        vec![],
    )?;
    let mut deployment = record(net, &setup, "deploy all three Data2 programs")?;
    for i in 0..3 {
        deployment["tx"]["outputs_data"][i] = Value::Null;
    }
    let hash = committed_transaction_hash(&deployment)?;
    let deps = |indexes: &[u64]| {
        let mut out = vec![json!({"out_point":out_point(groups,0),"dep_type":"dep_group"})];
        out.extend(indexes.iter().map(|i| json!({"out_point":out_point(hash,*i),"dep_type":"code"})));
        out
    };
    let ty = |index: usize, args: &[u8]| json!({"code_hash":hashes[index],"hash_type":"data2","args":hex0x(args)});
    let issuer = ty(0, &creation_id(hash, 3, 0)?[..20]);
    let issuer_hash = script(&issuer)?.calc_script_hash();
    let class_args = [&issuer_hash.as_slice()[..20], &0u32.to_be_bytes()].concat();
    let class = ty(1, &class_args);
    let token = ty(2, &[class_args.as_slice(), &0u32.to_be_bytes()].concat());
    let spend = |parent: &Value, i: u64, outputs: Vec<Value>, data: Vec<&str>, indexes: &[u64]| {
        transaction(
            &[input(parent, i)],
            outputs,
            data.into_iter().map(str::to_owned).collect(),
            deps(indexes),
            vec!["0x".into()],
            vec![],
        )
    };
    let mut rejected = vec![];
    let reject = |tx: Value, label: &str, source: &str, code: &str, exit: i64| -> Result<Value> {
        let mut reason = net.dry_run_rejects(&tx, label, Some(source), Some(code), Some(exit))?;
        reason["tx"] = tx;
        Ok(reason)
    };
    let mut tx = spend(&deployment, 3, vec![typed(funded, &alice, &issuer)], vec!["0x0000000000000000000000"], &[0])?;
    rejected.push(reject(tx.clone(), "missing issuer signature", "Inputs[0].Lock", &secp, -2)?);
    let mut wrong = tx.clone();
    wrong["outputs"][0]["type"] = ty(0, &creation_id(hash, 3, 1)?[..20]);
    sign(&mut wrong, &alice_key)?;
    rejected.push(reject(wrong, "wrong issuer output index", "Outputs[0].Type", &hashes[0], 7)?);
    sign(&mut tx, &alice_key)?;
    let create = record(net, &tx, "create issuer")?;

    let class_cap = 2_000 * SHANNONS;
    let issuer_cap = funded - class_cap;
    let mut tx = spend(
        &create,
        0,
        vec![typed(issuer_cap, &alice, &issuer), typed(class_cap, &alice, &class)],
        vec!["0x0000000001000000000000", "0x00000000030000000000000141000142000143"],
        &[0, 1],
    )?;
    let mut wrong = tx.clone();
    wrong["outputs"][1]["type"] = ty(1, &[&issuer_hash.as_slice()[..20], &1u32.to_be_bytes()].concat());
    sign(&mut wrong, &alice_key)?;
    rejected.push(reject(wrong, "nonconsecutive class", "Outputs[1].Type", &hashes[1], 18)?);
    sign(&mut tx, &alice_key)?;
    let register = record(net, &tx, "increment issuer and create class")?;

    let mut tx = spend(
        &register,
        1,
        vec![typed(class_cap, &bob, &class)],
        vec!["0x00000000030000000000000141000142000144"],
        &[1],
    )?;
    let mut wrong = tx.clone();
    wrong["outputs_data"][0] = json!("0x00000000030000000000000145000142000144");
    sign(&mut wrong, &alice_key)?;
    rejected.push(reject(wrong, "changed class name", "Inputs[0].Type", &hashes[1], 16)?);
    sign(&mut tx, &alice_key)?;
    let revise = record(net, &tx, "transfer class and change renderer")?;

    // A local Data2 class cannot satisfy the historical Aggron Type binding.
    let mut mint = spend(
        &revise,
        0,
        vec![typed(class_cap / 2, &bob, &class), typed(class_cap / 2, &bob, &token)],
        vec!["0x00000000030000000100000141000142000144", "0x0001020304050607080000"],
        &[1, 2],
    )?;
    sign(&mut mint, &bob_key)?;
    rejected.push(reject(mint, "unrecognized Data2 parent", "Outputs[1].Type", &hashes[2], 14)?);
    let mut retire = spend(&revise, 0, vec![output(class_cap, &bob)], vec!["0x"], &[1])?;
    sign(&mut retire, &alice_key)?;
    rejected.push(reject(retire.clone(), "old owner", "Inputs[0].Lock", &secp, -31)?);
    sign(&mut retire, &bob_key)?;
    let retire = record(net, &retire, "new owner retires unissued class")?;

    let mut burn = spend(&register, 0, vec![output(issuer_cap, &alice)], vec!["0x"], &[0])?;
    sign(&mut burn, &alice_key)?;
    rejected.push(reject(burn, "issuer still counts the retired class", "Inputs[0].Type", &hashes[0], 10)?);
    let mut tx = spend(&register, 0, vec![typed(issuer_cap, &alice, &issuer)], vec!["0x0000000001000000010000"], &[0])?;
    sign(&mut tx, &alice_key)?;
    let increment = record(net, &tx, "issuer increments set count")?;
    Ok(json!({"code_sha256":codes.iter().map(|v|sha256_hex(v)).collect::<Vec<_>>(),
        "genesis_cellbase":first,"genesis_dep_groups":groups,"deployment":deployment,
        "create":create,"register":register,"revise":revise,"retire":retire,"increment":increment,"rejected":rejected}))
}

fn main() -> Result<()> {
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = Command::new(&binary).arg("--version").output()?;
    let version = String::from_utf8(version.stdout)?;
    let pin = include_str!("../ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &pin[..7])), "unexpected CKB version {version}");
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let info = net.rpc("get_blockchain_info", vec![])?;
    ensure!(info["chain"] == "ckb_integration_test");
    let network = json!({"chain_id":info["chain"],"genesis_hash":genesis["header"]["hash"]});
    let (original, cellscript) = match std::env::args().nth(1).as_deref() {
        None => (
            run(&mut net, &genesis, "target/oracle/reference/build/release")?,
            run(&mut net, &genesis, "target/artifacts")?,
        ),
        Some("--review") => (Value::Null, run(&mut net, &genesis, "target/nft-review")?),
        Some(other) => bail!("invalid option {other}"),
    };
    net.stop();
    let report = json!({"ckb":version.trim(),"revision":pin,"binary_sha256":sha256_hex(&fs::read(binary)?),
        "network":network,"original":original,"cellscript":cellscript});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}

#[cfg(test)]
mod receipts;
