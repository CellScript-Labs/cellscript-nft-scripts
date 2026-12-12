// SPDX-License-Identifier: MIT
//! Measure one exact Type group and independently verify all scripts in the transaction.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;

use ckb_testtool::{
    builtin::ALWAYS_SUCCESS,
    ckb_hash::new_blake2b,
    ckb_script::ScriptGroupType,
    ckb_types::{
        bytes::Bytes,
        core::{Capacity, ScriptHashType, TransactionBuilder, TransactionView},
        packed,
        prelude::*,
    },
    context::Context,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs};

const MAX_CYCLES: u64 = 100_000_000;
const AGGRON_TX: &str = "f11ccb6079c1a4b3d86abe2c574c5db8d2fd3505fdc1d5970b69b31864a4bd1c";
const CLASS_CODE: &str = "095b8c0b4e51a45f953acd1fcd1e39489f2675b4bc94e7af27bb38958790e3fc";
const AGGRON_SHA: &str = "9d05ab68ce9ef39088038f4fe427296361ac2a728eb1bc2521c93e0f4bfe5f79";

fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn issuer_data(classes: u32, sets: u32) -> Vec<u8> {
    [&[0][..], &classes.to_be_bytes(), &sets.to_be_bytes(), &[0, 0]].concat()
}
fn class_data(total: u32, issued: u32, policy: u8) -> Vec<u8> {
    [&[0][..], &total.to_be_bytes(), &issued.to_be_bytes(), &[policy, 0, 1, 65, 0, 1, 66, 0, 1, 67]].concat()
}
fn token_data(policy: u8, state: u8, extension: &[u8]) -> Vec<u8> {
    [&[0, 1, 2, 3, 4, 5, 6, 7, 8, policy, state][..], extension].concat()
}

fn witness(n: usize) -> Vec<u8> {
    packed::WitnessArgs::new_builder().lock(Some(Bytes::from(vec![0; n])).pack()).build().as_slice().to_vec()
}
fn prev(n: usize) -> packed::OutPoint {
    packed::OutPoint::new_builder().tx_hash([0x44; 32].pack()).index(n as u32 + 13).build()
}
fn issuer_args(index: u64) -> Vec<u8> {
    let first = packed::CellInput::new_builder().previous_output(prev(0)).build();
    let mut h = new_blake2b();
    h.update(first.as_slice());
    h.update(&index.to_le_bytes());
    let mut digest = [0; 32];
    h.finalize(&mut digest);
    digest[..20].to_vec()
}

fn args(s: &packed::Script, raw: Vec<u8>) -> packed::Script {
    s.clone().as_builder().args(Bytes::from(raw).pack()).build()
}
fn code(ctx: &mut Context, elf: &[u8]) -> packed::Script {
    let point = ctx.deploy_cell(Bytes::copy_from_slice(elf));
    ctx.build_script_with_hash_type(&point, ScriptHashType::Data2, Bytes::new()).unwrap()
}
fn aggron(ctx: &mut Context) -> packed::Script {
    let raw = include_bytes!("../fixtures/aggron-class.elf");
    assert_eq!(sha(raw), AGGRON_SHA);
    let output: ckb_jsonrpc_types::CellOutput =
        serde_json::from_str(include_str!("../fixtures/aggron-class.json")).unwrap();
    let tx: [u8; 32] = hex::decode(AGGRON_TX).unwrap().try_into().unwrap();
    let point = packed::OutPoint::new_builder().tx_hash(tx.pack()).index(1u32).build();
    ctx.create_cell_with_out_point(point.clone(), output.into(), Bytes::from_static(raw));
    let class = ctx.build_script(&point, Bytes::new()).unwrap();
    assert_eq!(hex::encode(class.code_hash().as_slice()), CLASS_CODE);
    class
}

struct Programs {
    issuer: Vec<u8>,
    class: Vec<u8>,
    nft: Vec<u8>,
}
impl Programs {
    fn load(dir: &str) -> Self {
        let load = |s: &str| fs::read(format!("{dir}/{s}-type")).unwrap();
        Self { issuer: load("issuer"), class: load("class"), nft: load("nft") }
    }
    fn get(&self, name: &str) -> &[u8] {
        match name {
            "issuer" => &self.issuer,
            "class" => &self.class,
            "nft" => &self.nft,
            _ => panic!("unknown Type"),
        }
    }
}

struct Fixture {
    ctx: Context,
    lock: packed::Script,
    issuer: packed::Script,
    class: packed::Script,
    nft: packed::Script,
    legacy: packed::Script,
    inputs: Vec<(packed::CellOutput, Vec<u8>)>,
    outputs: Vec<(packed::CellOutput, Vec<u8>)>,
    deps: Vec<packed::CellDep>,
    witnesses: Vec<Vec<u8>>,
}
impl Fixture {
    fn new(p: &Programs) -> Self {
        let mut ctx = Context::new_with_deterministic_rng();
        let lock = code(&mut ctx, &ALWAYS_SUCCESS);
        let issuer = args(&code(&mut ctx, &p.issuer), issuer_args(0));
        let class = code(&mut ctx, &p.class);
        let nft = code(&mut ctx, &p.nft);
        let legacy = aggron(&mut ctx);
        Self {
            ctx,
            lock,
            issuer,
            class,
            nft,
            legacy,
            inputs: vec![],
            outputs: vec![],
            deps: vec![],
            witnesses: vec![witness(65)],
        }
    }
    fn class_for(&self, id: u32, deployed: bool) -> packed::Script {
        let prefix = self.issuer.calc_script_hash();
        args(if deployed { &self.legacy } else { &self.class }, [&prefix.as_slice()[..20], &id.to_be_bytes()].concat())
    }
    fn token(&self, class: u32, token: u32) -> packed::Script {
        let c = self.class_for(class, true).args().raw_data();
        args(&self.nft, [c.as_ref(), &token.to_be_bytes()].concat())
    }
    fn cell(&self, owner: u8, ty: Option<&packed::Script>, capacity: u64) -> packed::CellOutput {
        packed::CellOutput::new_builder()
            .lock(args(&self.lock, vec![owner]))
            .type_(ty.cloned().pack())
            .capacity(capacity)
            .build()
    }
    fn spend(&mut self, owner: u8, ty: Option<&packed::Script>, data: Vec<u8>) {
        self.inputs.push((self.cell(owner, ty, 10_000_000_000_000), data));
    }
    fn send(&mut self, owner: u8, ty: Option<&packed::Script>, data: Vec<u8>) {
        self.outputs.push((self.cell(owner, ty, 1_000_000_000_000), data));
    }
    fn dep(&mut self, owner: u8, ty: Option<&packed::Script>) {
        let out = prev(self.deps.len() + 100);
        self.ctx.create_cell_with_out_point(out.clone(), self.cell(owner, ty, 1_000_000_000_000), Bytes::new());
        self.deps.push(packed::CellDep::new_builder().out_point(out).build());
    }
    fn finish(mut self) -> (Context, TransactionView) {
        if self.outputs.is_empty() {
            self.send(0, None, vec![]);
        }
        let mut b = TransactionBuilder::default().cell_deps(self.deps);
        for (i, (cell, data)) in self.inputs.into_iter().enumerate() {
            self.ctx.create_cell_with_out_point(prev(i), cell, data.into());
            b = b.input(packed::CellInput::new_builder().previous_output(prev(i)).build());
        }
        for (cell, data) in self.outputs {
            b = b.output(cell).output_data(Bytes::from(data).pack());
        }
        let tx = self.ctx.complete_tx(b.witnesses(self.witnesses.into_iter().map(|w| Bytes::from(w).pack())).build());
        (self.ctx, tx)
    }
}

fn measure(ctx: &Context, tx: &TransactionView, script: &packed::Script, elf: &[u8], expected: i8) -> Value {
    let observed = cost_trace::measure(ctx, tx, script, ScriptGroupType::Type, MAX_CYCLES);
    assert_eq!(observed.status, "measured", "{:?}", observed.unavailable_reason);
    assert_eq!(observed.exit_code, Some(expected));
    let [vm] = observed.vms.as_slice() else { panic!("single group expected") };
    assert_eq!(vm.program_sha256, sha(elf));
    assert_eq!(vm.vm_version, 2);
    let checked = ctx.verify_tx(tx, MAX_CYCLES);
    assert_eq!(checked.is_ok(), expected == 0, "whole transaction {checked:?}");
    let lock = packed::Script::new_builder().args(Bytes::from(vec![0; 20]).pack()).build();
    let output = packed::CellOutput::new_builder().lock(lock).build();
    let occupied = output.occupied_capacity(Capacity::bytes(elf.len()).unwrap()).unwrap().as_u64();
    assert_eq!(occupied, (elf.len() as u64 + 61) * 100_000_000);
    json!({"exit":observed.exit_code,"cycles":observed.authoritative_cycles.unwrap(),
        "stack_bytes":vm.observed_stack_bytes,"touched_bytes":vm.touched_guest_page_bytes,
        "tx_bytes":tx.data().as_slice().len(),"tx_sha256":sha(tx.data().as_slice()),"whole_cycles":checked.ok(),
        "script_hash":hex::encode(script.calc_script_hash().as_slice()),"elf_bytes":elf.len(),
        "elf_sha256":sha(elf),"code_cell_shannons":occupied})
}

struct Suite {
    original: Programs,
    native: Programs,
    rows: Vec<Value>,
    names: BTreeSet<String>,
}
impl Suite {
    fn pair(&mut self, entry: &str, name: &str, expected: i8, build: impl Fn(&mut Fixture) -> packed::Script) {
        eprintln!("{entry} {name}");
        assert!(self.names.insert(format!("{entry}/{name}")));
        let run = |p: &Programs| {
            let mut fixture = Fixture::new(p);
            let target = build(&mut fixture);
            let (ctx, tx) = fixture.finish();
            measure(&ctx, &tx, &target, p.get(entry), expected)
        };
        self.rows.push(json!({"entry":entry,"case":name,"expected":expected,"rust":run(&self.original),"cellscript":run(&self.native)}));
    }
}
impl Suite {
    fn issuers(&mut self) {
        for (name, index, exit) in [
            ("create", 0, 0),
            ("nonzero-index", 2, 0),
            ("wrong-id", 1, 7),
            ("short-args", 0, 7),
            ("duplicate", 0, 6),
            ("class-count", 0, 8),
            ("set-count", 0, 9),
            ("version", 0, 11),
            ("short-info", 0, 5),
            ("opaque-tail", 0, 0),
        ] {
            self.pair("issuer", name, exit, |f| {
                f.spend(0, None, vec![]);
                for _ in 0..index {
                    f.send(0, None, vec![]);
                }
                let mut id = issuer_args(index);
                if name == "wrong-id" {
                    id[19] ^= 1;
                }
                if name == "short-args" {
                    id.pop();
                }
                let ty = args(&f.issuer, id);
                let mut data = issuer_data((name == "class-count") as u32, (name == "set-count") as u32);
                if name == "version" {
                    data[0] = 1;
                }
                if name == "short-info" {
                    data[10] = 1;
                }
                if name == "opaque-tail" {
                    data.extend([0xde, 0xad]);
                }
                f.send(0, Some(&ty), data.clone());
                if name == "duplicate" {
                    f.send(1, Some(&ty), data);
                }
                ty
            });
        }
        for (name, before, after, exit) in [
            ("growth", (0, 0), Some((1, 1)), 0),
            ("u32-max", (255, 65535), Some((u32::MAX, u32::MAX)), 0),
            ("decrease-classes", (256, 1), Some((255, 1)), 8),
            ("decrease-both", (1, 1), Some((0, 0)), 9),
            ("destroy", (0, 0), None, 0),
            ("destroy-active", (1, 0), None, 10),
        ] {
            self.pair("issuer", name, exit, |f| {
                let ty = f.issuer.clone();
                f.spend(0, Some(&ty), issuer_data(before.0, before.1));
                if let Some((a, b)) = after {
                    f.send(0, Some(&ty), issuer_data(a, b));
                }
                ty
            });
        }
    }

    fn classes(&mut self) {
        for (name, start, delta, ids, exit) in [
            ("create", 8, 1, vec![8], 0),
            ("ordered", 255, 2, vec![255, 256], 0),
            ("last-id", u32::MAX - 1, 1, vec![u32::MAX - 1], 0),
            ("misordered", 8, 2, vec![9, 8], 18),
            ("missing-parent", 8, 1, vec![8], 6),
            ("wrong-delta", 8, 2, vec![8], 14),
            ("no-growth", 8, 0, vec![8], 8),
            ("preissued", 8, 1, vec![8], 15),
            ("missing-parent-output", 0, 1, vec![0], 5),
        ] {
            self.pair("class", name, exit, |f| {
                let parent = f.issuer.clone();
                f.spend(0, (name != "missing-parent").then_some(&parent), issuer_data(start, 0));
                if name != "missing-parent-output" {
                    f.send(0, Some(&parent), issuer_data(start + delta, 0));
                }
                for &id in &ids {
                    f.send(0, Some(&f.class_for(id, false)), class_data(10, (name == "preissued") as u32, 0));
                }
                f.class_for(ids[0], false)
            });
        }
        for (name, exit) in [
            ("issue", 0),
            ("unlimited", 0),
            ("over-limit", 13),
            ("issued-drop", 15),
            ("renderer", 0),
            ("trailing", 0),
            ("policy", 16),
            ("name", 16),
            ("description", 16),
            ("total", 16),
            ("short-name", 12),
            ("short-description", 12),
            ("short-renderer", 12),
            ("version", 11),
            ("count-mismatch", 14),
            ("destroy", 0),
            ("destroy-active", 17),
            ("long-name", 0),
        ] {
            self.pair("class", name, exit, |f| {
                let ty = f.class_for(2, false);
                let total = if name == "unlimited" { 0 } else { 3 };
                let mut old = class_data(total, if name == "destroy" { 0 } else { 1 }, 0);
                let mut new = class_data(total, 2, 0);
                match name {
                    "unlimited" => new[5..9].copy_from_slice(&u32::MAX.to_be_bytes()),
                    "over-limit" => new[8] = 4,
                    "issued-drop" => new[8] = 0,
                    "renderer" => new[18] = 0,
                    "trailing" => new.extend([0, 1, 0, 0]),
                    "policy" => new[9] = 1,
                    "name" => new[12] = 99,
                    "description" => new[15] = 99,
                    "total" => new[4] = 4,
                    "short-name" => new[10] = 1,
                    "short-description" => new[13] = 1,
                    "short-renderer" => new[16] = 1,
                    "version" => new[0] = 1,
                    "long-name" => {
                        for buf in [&mut old, &mut new] {
                            buf[11] = 17;
                            buf.splice(12..13, [3; 17]);
                        }
                    }
                    _ => {}
                }
                f.spend(0, Some(&ty), old);
                if !name.starts_with("destroy") {
                    f.send(0, Some(&ty), new.clone());
                }
                if name == "count-mismatch" {
                    f.send(0, Some(&f.class_for(3, false)), new);
                }
                ty
            });
        }
    }
    fn minting(&mut self) {
        for (name, start, delta, ids, exit) in [
            ("aggron-mint", 0, 1, vec![0], 0),
            ("aggron-batch", 255, 2, vec![255, 256], 0),
            ("aggron-u32", u32::MAX - 1, 1, vec![u32::MAX - 1], 0),
            ("aggron-gap", 3, 1, vec![4], 21),
            ("aggron-order", 3, 2, vec![4, 3], 21),
            ("aggron-duplicate", 3, 2, vec![3, 3], 21),
            ("aggron-delta", 3, 2, vec![3], 20),
            ("aggron-no-growth", 3, 0, vec![3], 15),
            ("aggron-config", 3, 1, vec![3], 22),
            ("aggron-length", 3, 1, vec![3], 19),
            ("aggron-version", 3, 1, vec![3], 11),
            ("data2-parent", 3, 1, vec![3], 14),
            ("aggron-wrong-parent", 3, 1, vec![3], 14),
            ("aggron-no-output", 0, 1, vec![0], 12),
        ] {
            self.pair("nft", name, exit, |f| {
                let parent = f.class_for(if name == "aggron-wrong-parent" { 4 } else { 3 }, name != "data2-parent");
                f.spend(0, Some(&parent), class_data(0, start, 0x23));
                if name != "aggron-no-output" {
                    f.send(0, Some(&parent), class_data(0, start + delta, 0x23));
                }
                for &id in &ids {
                    let mut data = token_data(0x23, 0, &[]);
                    match name {
                        "aggron-config" => data[9] = 0,
                        "aggron-length" => data.truncate(10),
                        "aggron-version" => data[0] = 1,
                        _ => {}
                    }
                    f.send(0, Some(&f.token(3, id)), data);
                }
                f.token(3, ids[0])
            });
        }
    }
}
#[test]
fn paired_groups() {
    let mut suite = Suite {
        original: Programs::load("target/oracle/reference/build/release"),
        native: Programs::load("target/artifacts"),
        rows: vec![],
        names: BTreeSet::new(),
    };
    suite.issuers();
    suite.classes();
    suite.minting();
    suite.tokens();
    suite.witnesses();
    let report = serde_json::to_string_pretty(&suite.rows).unwrap() + "\n";
    fs::write("target/measurements.json", &report).unwrap();
    assert_eq!(report, fs::read_to_string("docs/measurements.json").unwrap());
}
impl Suite {
    fn tokens(&mut self) {
        for (name, policy, from, to, transfer, exit) in [
            ("claim", 0, 0, 1, false, 0),
            ("lock", 0, 0, 2, false, 0),
            ("claim-and-lock", 0, 0, 3, false, 0),
            ("ignore-high-bits", 0, 0, 252, false, 0),
            ("unclaim", 0, 1, 0, false, 25),
            ("unlock", 0, 2, 0, false, 26),
            ("claim-blocked", 1, 0, 1, false, 27),
            ("lock-blocked", 2, 0, 2, false, 28),
            ("transfer", 0, 1, 1, true, 0),
            ("early-transfer", 16, 0, 0, true, 29),
            ("late-transfer", 32, 1, 1, true, 30),
            ("claim-transfer", 16, 0, 1, true, 29),
            ("locked-claim", 0, 2, 3, false, 35),
            ("locked-transfer", 0, 2, 2, true, 36),
            ("double-failure", 3, 0, 3, true, 27),
            ("characteristic", 0, 0, 0, false, 0),
            ("immutable", 8, 0, 0, false, 23),
            ("locked-change", 0, 2, 2, false, 39),
            ("configuration", 0, 0, 0, false, 24),
            ("bad-version", 0, 0, 0, false, 11),
            ("short", 0, 0, 0, false, 19),
            ("short-args", 0, 0, 0, false, 7),
            ("unequal-families", 0, 0, 0, false, 20),
            ("different-id", 0, 0, 0, false, 19),
            ("only-new-id", 0, 0, 0, false, 4),
            ("same-family", 0, 0, 0, false, 0),
        ] {
            self.pair("nft", name, exit, |f| {
                let mut ty = f.token(2, 1);
                if name == "short-args" {
                    ty = args(&ty, vec![0; 27]);
                }
                let before = token_data(policy, from, &[]);
                let mut after = token_data(policy, to, &[]);
                match name {
                    "characteristic" | "immutable" | "locked-change" => after[1] = 0,
                    "configuration" => after[9] = 3,
                    "bad-version" => after[0] = 1,
                    "short" => after.truncate(10),
                    _ => {}
                }
                let other = f.token(2, 2);
                f.spend(0, Some(&ty), before.clone());
                if name == "same-family" {
                    f.spend(0, Some(&other), before);
                }
                f.send(
                    transfer as u8,
                    Some(if name == "different-id" || name == "only-new-id" { &other } else { &ty }),
                    after.clone(),
                );
                if name == "same-family" || name == "unequal-families" {
                    f.send(0, Some(&other), after);
                }
                if name == "only-new-id" {
                    return other;
                }
                ty
            });
        }
        for (name, policy, state, tail, exit) in [
            ("append", 0, 0, "abc", 0),
            ("shorten", 0, 0, "a", 31),
            ("prefix", 0, 0, "xz", 32),
            ("locked-append", 0, 2, "abc", 37),
            ("fixed-length", 4, 0, "abc", 31),
            ("fixed-overwrite", 4, 0, "xy", 0),
            ("locked-fixed-overwrite", 4, 2, "xy", 0),
        ] {
            self.pair("nft", name, exit, |f| {
                let ty = f.token(3, 1);
                f.spend(0, Some(&ty), token_data(policy, state, b"ab"));
                f.send(0, Some(&ty), token_data(policy, state, tail.as_bytes()));
                ty
            });
        }
        for (name, policy, state, exit) in [
            ("burn", 0, 0, 0),
            ("burn-claimed", 0, 1, 0),
            ("early-burn", 64, 0, 33),
            ("late-burn", 128, 1, 34),
            ("locked-burn", 0, 2, 38),
        ] {
            self.pair("nft", name, exit, |f| {
                let ty = f.token(3, 1);
                f.spend(0, Some(&ty), token_data(policy, state, &[]));
                ty
            });
        }
        for (name, exit) in [
            ("issuer-approval", 0),
            ("class-approval", 0),
            ("wrong-class", 25),
            ("wrong-lock", 25),
            ("second-dep", 25),
            ("wrong-issuer", 25),
            ("absolute-lock", 0),
            ("approved-transfer", 36),
            ("approved-change", 39),
            ("approved-burn", 0),
            ("approved-burn-malformed", 0),
        ] {
            self.pair("nft", name, exit, |f| {
                let ty = f.token(3, 1);
                let authority = match name {
                    "class-approval" => f.class_for(3, true),
                    "wrong-class" => f.class_for(4, true),
                    "wrong-issuer" => args(&f.issuer, vec![55; 20]),
                    _ => f.issuer.clone(),
                };
                if name == "second-dep" {
                    f.dep(0, None);
                }
                if name == "absolute-lock" {
                    f.spend(1, None, vec![]);
                    f.witnesses.push(witness(65));
                }
                f.dep(u8::from(matches!(name, "wrong-lock" | "absolute-lock")), Some(&authority));
                let mut before = token_data(0, 3, &[]);
                if name == "approved-burn-malformed" {
                    before.clear();
                }
                f.spend(0, Some(&ty), before);
                if !name.starts_with("approved-burn") {
                    let mut after = token_data(0, 0, &[]);
                    if name == "approved-change" {
                        after[5] = 2;
                    }
                    f.send(u8::from(name == "approved-transfer"), Some(&ty), after);
                }
                ty
            });
        }
    }

    fn witnesses(&mut self) {
        let fields = packed::WitnessArgs::new_builder()
            .lock(Some(Bytes::new()).pack())
            .input_type(Some(Bytes::from_static(b"in")).pack())
            .output_type(Some(Bytes::from_static(b"out")).pack())
            .build()
            .as_slice()
            .to_vec();
        for (name, slots, exit) in [
            ("absent", vec![], 40),
            ("raw-empty", vec![vec![]], 40),
            ("none", vec![packed::WitnessArgs::default().as_slice().to_vec()], 40),
            ("some-empty", vec![witness(0)], 0),
            ("over-entry-limit", vec![witness(4097)], 0),
            ("fields", vec![fields.clone()], 0),
            ("extra-raw", vec![witness(65), vec![], vec![0xff; 33]], 0),
            ("same-lock-first", vec![witness(0), vec![]], 0),
            ("same-lock-last", vec![vec![], witness(0)], 40),
            ("other-lock-first", vec![witness(0), vec![]], 40),
            ("other-lock-last", vec![vec![], witness(0)], 0),
        ] {
            self.pair("nft", name, exit, |f| {
                let ty = f.token(3, 1);
                if name.starts_with("same-lock") {
                    f.spend(0, None, vec![]);
                }
                if name.starts_with("other-lock") {
                    f.spend(1, None, vec![]);
                }
                f.spend(0, Some(&ty), token_data(0, 0, &[]));
                f.witnesses = slots.clone();
                ty
            });
        }
        for (name, offset) in [
            ("size", 0),
            ("first", 4),
            ("second", 8),
            ("third", 12),
            ("lock-len", 16),
            ("input-len", 20),
            ("output-len", 26),
        ] {
            self.pair("issuer", &format!("malformed-{name}"), 40, |f| {
                let ty = f.issuer.clone();
                let mut corrupt = fields.clone();
                corrupt[offset] = 255;
                f.witnesses = vec![corrupt];
                f.spend(0, Some(&ty), issuer_data(0, 0));
                ty
            });
        }
    }
}
