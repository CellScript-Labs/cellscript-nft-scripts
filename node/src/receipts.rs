// SPDX-License-Identifier: MIT
//! Offline signed receipt verification with the original genesis system scripts.
use super::*;
use ckb_testtool::{ckb_chain_spec::ChainSpec, context::Context as Vm};
use ckb_types::core::{BlockBuilder, HeaderView, TransactionView};

const LIMIT: u64 = 100_000_000;

fn genesis(root: &Path, network: &Value, run: &Value) -> Result<Vm> {
    let path = root.join(".deps/ckb/test/template/specs/integration.toml");
    let resource = serde_json::from_value(json!({"file":path}))?;
    let genesis = ChainSpec::load_from(&resource)
        .and_then(|spec| spec.build_genesis())
        .map_err(|e| anyhow::anyhow!(e.to_string()))?;
    ensure!(network == &json!({"chain_id":"ckb_integration_test","genesis_hash":hex0x(genesis.hash().as_slice())}));
    let mut vm = Vm::new_with_deterministic_rng();
    let transactions = genesis.transactions();
    ensure!(transactions.len() == 2);
    for (i, tx) in transactions.iter().enumerate() {
        let hash = hex0x(tx.hash().as_slice());
        ensure!(run[["genesis_cellbase", "genesis_dep_groups"][i]] == hash);
        for (index, (cell, bytes)) in tx.outputs_with_data_iter().enumerate() {
            vm.create_cell_with_out_point(packed::OutPoint::new(tx.hash(), index as u32), cell, bytes);
        }
    }
    Ok(vm)
}

fn block(receipt: &Value, tx: &TransactionView) -> Result<HeaderView> {
    let status = &receipt["status"];
    let raw = &receipt["header"];
    let header: HeaderView = serde_json::from_value::<ckb_jsonrpc_types::HeaderView>(raw.clone())?.into();
    ensure!(raw["hash"] == hex0x(header.hash().as_slice()));
    ensure!(status["block_hash"] == raw["hash"] && status["block_number"] == raw["number"]);
    ensure!(status["status"] == "committed" && status["tx_index"] == "0x1");
    let rpc: ckb_jsonrpc_types::TransactionView = serde_json::from_value(receipt["cellbase"].clone())?;
    let cellbase: packed::Transaction = rpc.inner.into();
    ensure!(receipt["cellbase"]["hash"] == hex0x(cellbase.calc_tx_hash().as_slice()));
    let cellbase = cellbase.into_view();
    ensure!(cellbase.is_cellbase() && receipt["cellbase"]["inputs"][0]["since"] == raw["number"]);
    let block = BlockBuilder::default().transaction(cellbase).transaction(tx.clone()).build();
    ensure!(block.transactions_root() == header.transactions_root());
    Ok(header)
}
fn unpack(v: &Value) -> Result<TransactionView> {
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(v.clone())?;
    let tx: packed::Transaction = rpc.into();
    Ok(tx.into_view())
}

fn insert(vm: &mut Vm, tx: &TransactionView) {
    for (i, (cell, data)) in tx.outputs_with_data_iter().enumerate() {
        vm.create_cell_with_out_point(packed::OutPoint::new(tx.hash(), i as u32), cell, data);
    }
}

fn replay(root: &Path, network: &Value, arm: &Value, dir: &str) -> Result<()> {
    let mut vm = genesis(root, network, arm)?;
    let posted = &arm["deployment"];
    let mut raw = posted["tx"].clone();
    let mut hashes = vec![];
    for (i, name) in ["issuer", "class", "nft"].into_iter().enumerate() {
        let code = fs::read(root.join(dir).join(format!("{name}-type")))?;
        ensure!(arm["code_sha256"][i] == sha256_hex(&code));
        ensure!(raw["outputs_data"][i].is_null());
        ensure!(raw["outputs"][i] == output((code.len() as u64 + 100) * SHANNONS, &always_success_lock("0x")));
        raw["outputs_data"][i] = json!(hex0x(&code));
        hashes.push(ckb_hash_hex(&code));
    }
    let deploy = unpack(&raw)?;
    ensure!(posted["tx_hash"] == hex0x(deploy.hash().as_slice()));
    let mut height = block(posted, &deploy)?.number();
    insert(&mut vm, &deploy);
    let owner = &raw["outputs"][3]["lock"];
    let recipient = &arm["revise"]["tx"]["outputs"][0]["lock"];
    ensure!(owner != recipient);
    let issuer = &arm["create"]["tx"]["outputs"][0]["type"];
    let class = &arm["register"]["tx"]["outputs"][1]["type"];
    let deployment = committed_transaction_hash(posted)?;
    let id = creation_id(deployment, 3, 0)?;
    ensure!(issuer == &json!({"code_hash":hashes[0],"hash_type":"data2","args":hex0x(&id[..20])}));
    let issuer_hash = script(issuer)?.calc_script_hash();
    let class_args = [&issuer_hash.as_slice()[..20], &0u32.to_be_bytes()].concat();
    ensure!(class == &json!({"code_hash":hashes[1],"hash_type":"data2","args":hex0x(&class_args)}));
    for (step, parent, previous, types, owner) in [
        ("create", "deployment", 3, vec![issuer], owner),
        ("register", "create", 0, vec![issuer, class], owner),
        ("revise", "register", 1, vec![class], recipient),
        ("retire", "revise", 0, vec![&Value::Null], recipient),
        ("increment", "register", 0, vec![issuer], owner),
    ] {
        let receipt = &arm[step];
        let v = &receipt["tx"];
        let tx = unpack(v)?;
        ensure!(receipt["tx_hash"] == hex0x(tx.hash().as_slice()));
        ensure!(tx.inputs().len() == 1 && tx.witnesses().len() == 1);
        ensure!(v["inputs"][0]["previous_output"] == out_point(committed_transaction_hash(&arm[parent])?, previous));
        ensure!(tx.outputs().len() == types.len());
        for (i, ty) in types.into_iter().enumerate() {
            ensure!(v["outputs"][i]["lock"] == *owner && v["outputs"][i]["type"] == *ty);
        }
        let header = block(receipt, &tx)?;
        ensure!(header.number() > height);
        height = header.number();
        let total = vm.verify_tx(&tx, LIMIT)?;
        ensure!(receipt["cycles"] == format!("0x{total:x}"), "cycle mismatch for {step}");
        insert(&mut vm, &tx);
    }
    ensure!(arm["rejected"].as_array().context("rejections")?.len() == 7);
    let secp = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";
    for (i, (source, code, exit)) in [
        ("Inputs[0].Lock", secp, -2),
        ("Outputs[0].Type", &hashes[0], 7),
        ("Outputs[1].Type", &hashes[1], 18),
        ("Inputs[0].Type", &hashes[1], 16),
        ("Outputs[1].Type", &hashes[2], 14),
        ("Inputs[0].Lock", secp, -31),
        ("Inputs[0].Type", &hashes[0], 10),
    ]
    .into_iter()
    .enumerate()
    {
        let record = &arm["rejected"][i];
        ensure!(record["matched_expected"] == true);
        ensure!(record["expected"] == json!({"source":source,"data_hash":code,"error_code":exit}));
        let tx = unpack(&record["tx"])?;
        let error = vm.verify_tx(&tx, LIMIT).unwrap_err().to_string();
        ensure!(
            error.contains(source) && error.contains(&code[2..]) && error.contains(&format!("error code {exit} ")),
            "unexpected control {error}"
        );
    }
    isolated_mint(&mut vm, arm)
}

#[test]
fn signed_history() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let path =
        std::env::var_os("NFT_RECEIPT").map(std::path::PathBuf::from).unwrap_or_else(|| root.join("docs/signed.json"));
    let report: Value = serde_json::from_slice(&fs::read(path)?)?;
    ensure!(report["revision"] == include_str!("../ckb.rev").trim());
    if std::env::var_os("NFT_REVIEW").is_some() {
        ensure!(report["original"].is_null());
        return replay(root, &report["network"], &report["cellscript"], "target/nft-review");
    }
    replay(root, &report["network"], &report["original"], "target/oracle/reference/build/release")?;
    replay(root, &report["network"], &report["cellscript"], "target/artifacts")
}
// This separate VM experiment starts with a synthetic pre-existing class.
// Only the code dependency has the original Aggron outpoint.
fn isolated_mint(vm: &mut Vm, arm: &Value) -> Result<()> {
    let authority = "0xf11ccb6079c1a4b3d86abe2c574c5db8d2fd3505fdc1d5970b69b31864a4bd1c";
    let outpoint: ckb_jsonrpc_types::OutPoint = serde_json::from_value(out_point(authority, 1))?;
    let code: ckb_jsonrpc_types::CellOutput = serde_json::from_str(include_str!("../../fixtures/aggron-class.json"))?;
    let code: packed::CellOutput = code.into();
    let class_hash = hex0x(code.type_().to_opt().context("class TYPE_ID")?.calc_script_hash().as_slice());
    ensure!(class_hash == "0x095b8c0b4e51a45f953acd1fcd1e39489f2675b4bc94e7af27bb38958790e3fc");
    vm.create_cell_with_out_point(
        outpoint.into(),
        code,
        Bytes::from_static(include_bytes!("../../fixtures/aggron-class.elf")),
    );
    let mut tx = arm["rejected"][4]["tx"].clone();
    let secp = &tx["outputs"][0]["lock"]["code_hash"];
    let (key, owner) = user(secp)?;
    let (holder_key, holder) = user(secp)?;
    let mut class = tx["outputs"][0]["type"].clone();
    class["code_hash"] = json!(class_hash);
    class["hash_type"] = json!("type");
    let source: ckb_jsonrpc_types::CellOutput = serde_json::from_value(typed(2_000 * SHANNONS, &owner, &class))?;
    let fake = packed::OutPoint::new_builder().tx_hash([0x88; 32].pack()).build();
    vm.create_cell_with_out_point(
        fake.clone(),
        source.into(),
        Bytes::from_static(b"\x00\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x01A\x00\x01B\x00\x01D"),
    );
    tx["inputs"][0]["previous_output"] = out_point(&hex0x(fake.tx_hash().as_slice()), 0);
    tx["cell_deps"][1]["out_point"] = out_point(authority, 1);
    tx["outputs"][0]["type"] = class;
    tx["outputs"][0]["lock"] = owner.clone();
    tx["outputs"][1]["lock"] = owner;
    tx["witnesses"][0] = json!("0x");
    let mut bad = tx.clone();
    bad["outputs_data"][1] = json!("0x0001020304050607080100");
    sign(&mut bad, &key)?;
    let reason = vm.verify_tx(&unpack(&bad)?, LIMIT).unwrap_err().to_string();
    ensure!(reason.contains("Outputs[1].Type") && reason.contains("error code 22 "));
    sign(&mut tx, &key)?;
    let mint = unpack(&tx)?;
    vm.verify_tx(&mint, LIMIT)?;
    insert(vm, &mint);
    let deps = vec![tx["cell_deps"][0].clone(), tx["cell_deps"][2].clone()];
    let token = &tx["outputs"][1]["type"];
    let cap = 1_000 * SHANNONS;
    let point = |tx: &TransactionView, index: u64| json!({"tx_hash":hex0x(tx.hash().as_slice()),"index":index});
    let mut transfer = transaction(
        &[point(&mint, 1)],
        vec![typed(cap, &holder, token)],
        vec!["0x0001020304050607080001".into()],
        deps.clone(),
        vec!["0x".into()],
        vec![],
    )?;
    sign(&mut transfer, &key)?;
    let moved = unpack(&transfer)?;
    vm.verify_tx(&moved, LIMIT)?;
    insert(vm, &moved);
    let mut destroy = transaction(
        &[point(&moved, 0)],
        vec![output(cap, &holder)],
        vec!["0x".into()],
        deps,
        vec!["0x".into()],
        vec![],
    )?;
    sign(&mut destroy, &key)?;
    let reason = vm.verify_tx(&unpack(&destroy)?, LIMIT).unwrap_err().to_string();
    ensure!(reason.contains("Inputs[0].Lock") && reason.contains("error code -31 "));
    sign(&mut destroy, &holder_key)?;
    vm.verify_tx(&unpack(&destroy)?, LIMIT)?;
    Ok(())
}
