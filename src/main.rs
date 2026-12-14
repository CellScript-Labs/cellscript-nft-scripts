// SPDX-License-Identifier: MIT
use camino::Utf8Path;
use cellscript::CompileOptions;
use cellscript_artifact_checker::{CheckerBudgets, check_bundle};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;

fn main() {
    fs::create_dir_all("target/artifacts").unwrap();
    let mut summary = vec![];
    for name in ["issuer", "class", "nft"] {
        let src = String::from("src/contracts.cell");
        let file = Utf8Path::new("target/artifacts").join(format!("{name}-type"));
        let opts = CompileOptions {
            target: Some("riscv64-elf".into()),
            target_profile: Some("ckb".into()),
            ..Default::default()
        };
        let program = cellscript::compile_path_with_executable_surface_policy(
            src.as_str(),
            opts,
            Some(cellscript::CompileEntryScope::Action(name.into())),
            cellscript::ExecutableSurfacePolicy::DenyFailClosed,
        )
        .unwrap_or_else(|e| panic!("{src}: {e:?}"));
        program.validate().unwrap();
        program.write_to_path(&file).unwrap();
        let meta = program.default_metadata_path(&file);
        program.write_metadata_to_path(&meta).unwrap();
        let (record, map) = program.write_verified_artifact_sidecars(&file).unwrap().unwrap();
        let metadata = fs::read(&meta).unwrap();
        let report = check_bundle(
            &fs::read(&file).unwrap(),
            &metadata,
            &fs::read(record).unwrap(),
            &fs::read(map).unwrap(),
            &CheckerBudgets::default(),
        )
        .unwrap();
        assert!(!report.semantic_equivalence_claimed);
        let strict = cellscript::proof_plan::soundness::check_metadata(&program.metadata, true);
        println!(
            "{name}   bytes={}   sha256={}   proof_records={}   strict_issues={}",
            program.artifact_bytes.len(),
            hex::encode(Sha256::digest(&program.artifact_bytes)),
            program.metadata.runtime.proof_plan.len(),
            strict.issue_count
        );
        assert_eq!(strict.issue_count, 0, "{name}: {:?}", strict.issues);
        let data: Value = serde_json::from_slice(&metadata).unwrap();
        let [action] = data["actions"].as_array().unwrap().as_slice() else { panic!("expected a single Type action") };
        assert_eq!(action["name"], name);
        assert_eq!(action["ckb_script_group"]["group_kind"], "type");
        assert_eq!(action["params"], json!([]));
        assert_eq!(action["fail_closed_runtime_features"], json!([]));
        let effects = &action["effects"];
        let typed = &data["typed_semantics"]["entries"][0];
        assert_eq!(typed["name"], name);
        assert_eq!(effects, &typed["effects"]);
        assert_eq!(effects["lifecycle_ops"], json!([]));
        assert_eq!(effects["process_ops"], json!([]));
        let reads = effects["context_reads"].as_array().unwrap();
        let reads_field =
            |kind: &str, access: &str| reads.iter().any(|r| r["source"]["kind"] == kind && r["access"] == access);
        assert!(reads_field("input", "witness"));
        assert!(reads_field("input", "cell-data") && reads_field("output", "cell-data"));
        assert_eq!(reads_field("cell-dep", "type-script"), name == "nft");
        assert_eq!(reads_field("cell-dep", "lock-script"), name == "nft");
        assert_eq!(reads_field("input", "since"), name == "issuer");
        if name == "nft" {
            let approval = data["functions"].as_array().unwrap().iter().find(|f| f["name"] == "approved").unwrap();
            let accesses = approval["ckb_runtime_accesses"].as_array().unwrap();
            assert!(
                accesses.iter().any(|r| r["provenance"]["source"]["resolved_source"] == "CellDep"
                    && r["provenance"]["index"]["value"] == 0)
            );
        }
        summary.push(json!({"entry":name,"compiler":include_str!("../compiler.rev").trim(),"artifact_metadata_schema":data["artifact_metadata_schema_version"],
            "elf_sha256":hex::encode(Sha256::digest(&program.artifact_bytes)),"elf_bytes":program.artifact_bytes.len(),
            "checked_bytes_sha256":hex::encode(Sha256::digest(include_bytes!("checked.cell"))),
            "strict_issues":strict.issue_count,"proof_records":program.metadata.runtime.proof_plan.len(),
            "checker_passed":true,"semantic_equivalence_claimed":report.semantic_equivalence_claimed,
            "effects":effects,"direct_group":action["ckb_script_group"]}));
    }
    fs::write("target/compiler.json", serde_json::to_string_pretty(&summary).unwrap() + "\n").unwrap();
}
