// SPDX-License-Identifier: MIT
//! Reproduce signed Type admissions and exact Recipe layouts.
use cellscript::{
    package::frozen_interface::{EntrySelection, FrozenCompiledModule, compile_module, compile_ordinary_module},
    protocol_bundle::{
        check_compiled_protocol_bundle, check_protocol_bundle_file,
        recipe::{Recipe, RecipeRole},
    },
};
use cellscript_ckb_adapter::{materialize_compiled_protocol_bundle_report, materialize_protocol_bundle_report};
use ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn hash(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(cellscript::ckb_blake2b256(bytes)))
}
fn decode(x: &Value) -> Vec<u8> {
    hex::decode(x.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}
fn number(x: &Value) -> u64 {
    u64::from_str_radix(x.as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap()
}
fn point(x: &Value) -> Value {
    json!({"index":number(&x["index"]),"tx_hash":x["tx_hash"]})
}
fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_string_pretty(data).unwrap() + "\n").unwrap()
}

// Bind the package and genesis from the archived lock, independently of transaction data.
fn stage(path: &Path) {
    fs::create_dir_all(path.join("src")).unwrap();
    fs::copy("src/contracts.cell", path.join("src/main.cell")).unwrap();
    fs::copy("src/checked.cell", path.join("src/checked.cell")).unwrap();
    for file in ["Cell.toml", "Cell.lock"] {
        fs::copy(Path::new("research/admission/package").join(file), path.join(file)).unwrap();
    }
}

fn cell(tx: &Value, i: usize) -> Value {
    let out = &tx["outputs"][i];
    let data = &tx["outputs_data"][i];
    let packed: packed::CellOutput =
        serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone()).unwrap().into();
    let commitment = hash(&[packed.as_slice(), &decode(data)].concat());
    json!({"cell_commitment":commitment,"capacity":number(&out["capacity"]),"lock":out["lock"],"type":out["type"],"data":data})
}
fn bytes(v: &[u8]) -> String {
    format!("0x{}", hex::encode(v))
}
fn sha(v: &[u8]) -> String {
    bytes(&Sha256::digest(v))
}
fn unpack(tx: &Value) -> packed::Transaction {
    serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone()).unwrap().into()
}
fn script_hash(script: &Value) -> String {
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(script.clone()).unwrap().into();
    bytes(script.calc_script_hash().as_slice())
}
struct Artifact {
    module: FrozenCompiledModule,
    name: &'static str,
    script: Value,
    descriptors: Vec<Value>,
    summary: Value,
}

fn compile(work: &Path, network: &Value, post: &Value, name: &'static str, index: usize, script: &Value) -> Artifact {
    let path = work.join("package").canonicalize().unwrap();
    let root = camino::Utf8Path::from_path(&path).unwrap();
    let entry = EntrySelection::Action(name.into());
    let module = compile_ordinary_module(root, "dev", Default::default(), entry.clone()).unwrap();
    let independent = compile_module(root, "dev", Default::default(), entry).unwrap();
    let [elf, metadata, record, map] = independent.bundle();
    let public = fs::read(format!("target/artifacts/{name}-type")).unwrap();
    eprintln!("{name} {} bytes / {}", elf.len(), sha(elf));
    assert_eq!(module.artifact(), elf);
    assert_eq!(public.as_slice(), elf);
    fs::write(work.join(format!("{name}-type")), elf).unwrap();
    let (chain, genesis) = module.deployment_network();
    assert_eq!(*network, json!({"chain_id":chain,"genesis_hash":genesis}));
    assert_eq!(script["code_hash"], hash(elf));
    assert_eq!(script["hash_type"], "data2");
    let strict = cellscript::proof_plan::soundness::check_metadata(module.metadata(), true);
    assert_eq!(strict.issue_count, 0, "{:?}", strict.issues);
    let action = &module.metadata().actions[0];
    assert_eq!(action.name, name);
    assert!(action.params.is_empty());
    let profile = &module.metadata().target_profile;
    assert_eq!(profile.minimum_vm_version, 2);
    assert_eq!(profile.deployment_hash_types, ["data2"]);
    let mut descriptors = vec![];
    let bin = format!("{name}.elf");
    let lower = format!("{name}-lowering.json");
    let source = format!("{name}-map.json");
    fs::write(work.join(&bin), elf).unwrap();
    fs::write(work.join(&lower), record).unwrap();
    fs::write(work.join(&source), map).unwrap();
    for mode in ["developer", "architect"] {
        let file = format!("{name}-{mode}.json");
        if mode == "developer" {
            write(&work.join(&file), &serde_json::to_value(module.metadata()).unwrap());
        } else {
            fs::write(work.join(&file), metadata).unwrap();
        }
        let sdk = format!("{name}-{mode}-sdk");
        let status = Command::new(std::env::var("SDK_CLI").unwrap())
            .current_dir(work)
            .args(["gen-builder", "--metadata", &file, "--target", "typescript", "--output", &sdk])
            .status()
            .unwrap();
        assert!(status.success());
        let mut item = json!({"id":name,"package_coordinate":module.package_coordinate(),"lock_node_id":module.lock_node_identity(),
            "entry":{"kind":"action","name":name},"script_role":"type",
            "files":{"artifact":bin,"metadata":file,"builder_manifest":format!("{sdk}/cellscript-builder-manifest.json")},
            "deployment":{"network":network,"artifact_hash":hex::encode(cellscript::ckb_blake2b256(elf)),"script":script,
            "code_cell_dep":{"out_point":{"tx_hash":post["tx_hash"],"index":index},"dep_type":"code"}}});
        if mode == "developer" {
            item["compiled_source"] = json!({"package":"package","environment":"dev"});
        } else {
            item["files"]["lowering_record"] = json!(lower);
            item["files"]["source_map"] = json!(source);
        }
        descriptors.push(item);
    }
    let summary = json!({"name":name,"public_elf_bytes":public.len(),"public_elf_sha256":sha(&public),"elf_bytes":elf.len(),"elf_sha256":sha(elf),"script_hash":script_hash(script),
        "strict_issues":strict.issue_count,"proof_records":module.metadata().runtime.proof_plan.len(),"effects":action.effects});
    Artifact { module, name, script: script.clone(), descriptors, summary }
}

fn main() {
    let work = Path::new("target/nft-review");
    stage(&work.join("package"));
    let input = fs::read("docs/signed.json").unwrap();
    let data: Value = serde_json::from_slice(&input).unwrap();
    let network = &data["network"];
    let arm = &data["cellscript"];
    let post = &arm["deployment"];
    assert_eq!(post["status"]["status"], "committed");
    let mint = &arm["rejected"][4];
    assert_eq!(mint["expected"]["error_code"], 14);
    let scripts = [
        &arm["create"]["tx"]["outputs"][0]["type"],
        &arm["register"]["tx"]["outputs"][1]["type"],
        &mint["tx"]["outputs"][1]["type"],
    ];
    let mut artifact = vec![];
    let mut restored = post["tx"].clone();
    for (i, name) in ["issuer", "class", "nft"].into_iter().enumerate() {
        artifact.push(compile(work, network, post, name, i, scripts[i]));
        let code = fs::read(work.join(format!("{name}-type"))).unwrap();
        assert_eq!(arm["code_sha256"][i], sha(&code));
        assert!(restored["outputs_data"][i].is_null());
        restored["outputs_data"][i] = json!(bytes(&code));
    }
    assert_eq!(post["tx_hash"], bytes(unpack(&restored).calc_tx_hash().as_slice()));
    let summaries = artifact.iter().map(|a| &a.summary).collect::<Vec<_>>();
    let mut report = json!({"compiler":include_str!("../compiler.rev").trim(),"sdk":include_str!("../sdk.rev").trim(),
        "public_compiler":fs::read_to_string("compiler.rev").unwrap().trim(),"source_sha256":sha(&fs::read("src/contracts.cell").unwrap()),
        "checked_bytes_sha256":sha(&fs::read("src/checked.cell").unwrap()),"receipt_sha256":sha(&input),"deployment":post["tx_hash"],"network":network,"artifacts":summaries});
    report["steps"] = json!(
        ["create", "register", "revise", "retire", "increment", "mint"]
            .map(|name| review(work, arm, network, &artifact, name))
    );
    write(&work.join("evidence.json"), &report);
}
fn review(work: &Path, arm: &Value, network: &Value, artifacts: &[Artifact], name: &str) -> Value {
    let (prev, index, active): (&str, usize, &[usize]) = match name {
        "create" => ("deployment", 3, &[0]),
        "register" => ("create", 0, &[0, 1]),
        "revise" => ("register", 1, &[1]),
        "retire" => ("revise", 0, &[1]),
        "increment" => ("register", 0, &[0]),
        "mint" => ("revise", 0, &[1, 2]),
        _ => unreachable!(),
    };
    let selected = active.iter().map(|i| &artifacts[*i]).collect::<Vec<_>>();
    let first = selected[0].name;
    let receipt = if name == "mint" { &arm["rejected"][4] } else { &arm[name] };
    let tx = &receipt["tx"];
    let original = unpack(tx);
    let tx_hash = bytes(original.calc_tx_hash().as_slice());
    if name == "mint" {
        assert_eq!(receipt["status"], "rejected");
        assert_eq!(receipt["expected"]["error_code"], 14);
    } else {
        assert_eq!(receipt["status"]["status"], "committed");
        assert_eq!(tx_hash, receipt["tx_hash"]);
    }
    assert_eq!(original.raw().inputs().len(), 1);
    let input = &tx["inputs"][0];
    let parent = &arm[prev];
    let prev_point = point(&input["previous_output"]);
    assert_eq!(prev_point, json!({"tx_hash":parent["tx_hash"],"index":index}));
    let mut spent = cell(&parent["tx"], index);
    spent["out_point"] = prev_point;
    spent["since"] = json!(number(&input["since"]));
    let outputs = (0..original.raw().outputs().len()).map(|i| cell(tx, i)).collect::<Vec<_>>();
    assert_eq!(outputs.len(), active.len());
    let inputs = vec![spent];
    let mut recipe = json!({"roots":selected.iter().map(|a|a.name).collect::<Vec<_>>(),"actions":{}});
    let mut roles = vec![];
    let deps = tx["cell_deps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| json!({"out_point":point(&d["out_point"]),"dep_type":d["dep_type"]}))
        .collect::<Vec<_>>();
    let mut dep_claims = vec![];
    for (j, a) in selected.iter().enumerate() {
        let consumed = inputs[0]["type"] == a.script;
        if !consumed {
            assert_eq!(outputs[j]["type"], a.script);
        }
        let (location, port) = if consumed { ("input", "before") } else { ("output", "after") };
        let ins = if j == 0 { vec!["before"] } else { vec![] };
        recipe["actions"][a.name] = json!({"inputs":ins,"outputs":["after"],
            "entry":{"entry":a.descriptors[0]["entry"],"location":location,"port":port,
            "script_role":"type","script":a.script}});
        for (loc, cells) in [("input", &inputs), ("output", &outputs)] {
            for (i, v) in cells.iter().enumerate() {
                roles.push(json!({"artifact":a.name,"name":format!("{loc}-{i}"),"location":loc,"index":i,"ownership":"shared-read",
                    "expected_lock":v["lock"],"expected_type":v["type"],"cell_commitment":v["cell_commitment"],"exact_capacity":v["capacity"]}));
            }
        }
        assert!(deps.contains(&a.descriptors[0]["deployment"]["code_cell_dep"]));
        for (i, d) in deps.iter().enumerate() {
            dep_claims.push(json!({"artifact":a.name,"name":format!("dependency-{i}"),"index":i,"cell_dep":d}));
        }
    }
    let parse = |v: Value| serde_json::from_value::<Recipe>(v).unwrap().plan().unwrap();
    let plan = parse(recipe.clone());
    let inputs =
        plan.bind_inputs([(RecipeRole::new(first, "before"), inputs[0].clone())].into_iter().collect()).unwrap();
    let outputs = plan
        .bind_outputs(selected.iter().zip(outputs).map(|(a, v)| (RecipeRole::new(a.name, "after"), v)).collect())
        .unwrap();
    assert_eq!(tx["header_deps"], json!([]));
    assert_eq!(original.witnesses().len(), 1);
    let raw = original.witnesses().get(0).unwrap().raw_data();
    let field = packed::WitnessArgs::from_slice(&raw).unwrap();
    assert!(field.input_type().is_none() && field.output_type().is_none());
    let lock = field.lock().to_opt().unwrap().raw_data();
    assert_eq!(lock.len(), 65);
    let mut input = json!({"schema":"cellscript-protocol-bundle-input-v1","network":network,
        "transaction":{"version":number(&tx["version"]),"inputs":inputs,"outputs":outputs,"cell_deps":deps,
            "header_deps":[],"witnesses":[{"lock":hash(&lock),"lock_bytes":bytes(&lock)}],
            "fee_policy_hash":hash(b"no-fee"),"change_policy_hash":hash(b"exact-outputs")},
        "roles":roles,"header_deps":[],"cell_deps":dep_claims,"witnesses":[]});
    let mut result = json!({"step":name,"node_status":if name=="mint"{"rejected-14"}else{"committed"},
        "tx_hash":tx_hash,"signed_sha256":sha(original.as_slice()),"bytes":original.as_slice().len(),"recipe":recipe});
    let modules = selected.iter().map(|a| (a.name.to_owned(), &a.module)).collect();
    let mut reports = vec![];
    for (i, mode) in ["developer", "architect"].into_iter().enumerate() {
        input["artifacts"] = json!(selected.iter().map(|a| &a.descriptors[i]).collect::<Vec<_>>());
        let check = |filename: &str, v: &Value| {
            let path = work.join(format!("{filename}-{mode}.json"));
            write(&path, v);
            if mode == "developer" {
                check_compiled_protocol_bundle(&serde_json::from_value(v.clone()).unwrap(), work, &modules)
            } else {
                check_protocol_bundle_file(&path)
            }
        };
        eprintln!("checking {name} {mode}");
        let report = check(name, &input).unwrap();
        assert_eq!(report.status, "ok", "{:?}", report.conflicts);
        for a in &selected {
            assert_eq!(report.evidence.metadata_transaction_validation[a.name].status, "ok");
        }

        let mut changed = input.clone();
        let mut sig = lock.to_vec();
        sig[0] ^= 1;
        changed["transaction"]["witnesses"][0]["lock_bytes"] = json!(bytes(&sig));
        let error = check("stale", &changed).unwrap_err();
        assert!(error.message.contains("witness[0].lock_bytes does not match"), "{error:?}");
        let mut changed = input.clone();
        changed["transaction"]["cell_deps"].as_array_mut().unwrap().swap(0, 1);
        let conflicts = check("swapped", &changed).unwrap().conflicts;
        assert!(conflicts.iter().any(|c| c.code == "PB203"));
        reports.push(report);
    }
    let [developer, architect] = reports.as_slice() else { unreachable!() };
    plan.check_compiled_projection(&developer.bundle).unwrap();
    plan.check_bundle(&architect.bundle).unwrap();
    let mut wrong = recipe.clone();
    wrong["actions"][first]["entry"]["script"]["args"] = json!("0x11");
    let misplaced = parse(wrong);
    assert!(misplaced.check_compiled_projection(&developer.bundle).is_err());
    assert!(misplaced.check_bundle(&architect.bundle).is_err());

    let dev = serde_json::to_vec(&developer).unwrap();
    let arch = serde_json::to_vec(&architect).unwrap();
    assert_ne!(developer.bundle_hash, architect.bundle_hash);
    assert!(materialize_protocol_bundle_report(&dev).is_err());
    assert!(materialize_compiled_protocol_bundle_report(&dev, &architect.bundle_hash).is_err());
    let (a, da) = materialize_compiled_protocol_bundle_report(&dev, &developer.bundle_hash).unwrap();
    let (b, db) = materialize_protocol_bundle_report(&arch).unwrap();
    assert_eq!(da.script_groups, db.script_groups);
    assert_eq!(da.script_groups.len(), selected.len());
    assert_eq!(da.artifact_assurance, "compiled-source");
    assert_eq!(db.artifact_assurance, "independent");
    for (mode, tx, ev) in [("developer", a, da), ("architect", b, db)] {
        assert_eq!(tx.data().as_slice(), original.as_slice());
        assert_eq!(ev.raw_transaction_hash, tx_hash);
        assert_eq!(ev.network_chain_id, network["chain_id"]);
        assert_eq!(ev.network_genesis_hash, network["genesis_hash"]);
        assert_eq!(ev.fee_shannons, 0);
        for a in &selected {
            let group = ev.script_groups.iter().find(|g| g.script_hash == script_hash(&a.script)).unwrap();
            assert_eq!(group.script_role, "type");
            let indexes = |cells: &[Value]| {
                cells.iter().enumerate().filter(|(_, v)| v["type"] == a.script).map(|(i, _)| i).collect::<Vec<_>>()
            };
            assert_eq!(
                group.input_indexes.iter().map(|v| v.global_index as usize).collect::<Vec<_>>(),
                indexes(&inputs)
            );
            assert_eq!(
                group.output_indexes.iter().map(|v| v.global_index as usize).collect::<Vec<_>>(),
                indexes(&outputs)
            );
        }
        result[mode] = json!({"admitted":true,"assurance":ev.artifact_assurance,"fee_shannons":ev.fee_shannons,"groups":ev.script_groups});
    }
    result["controls"] = json!({"stale_signature_commitment":true,"cell_dep_order":"PB203","wrong_recipe_identity":true,"assurance_mixing":true});
    result
}
