// SPDX-License-Identifier: MIT
use cellscript::package::frozen_interface::{EntrySelection, compile_module, compile_ordinary_module};
use std::{fs, path::Path};

fn build(package: &Path, entry: EntrySelection, destination: &str) {
    let path = package.canonicalize().unwrap();
    let root = camino::Utf8Path::from_path(&path).unwrap();
    let module = compile_ordinary_module(root, "dev", Default::default(), entry.clone()).unwrap();
    let independent = compile_module(root, "dev", Default::default(), entry).unwrap();
    let [elf, _, _, _] = independent.bundle();
    assert_eq!(module.artifact(), elf);
    assert_eq!(cellscript::proof_plan::soundness::check_metadata(module.metadata(), true).issue_count, 0);
    fs::write(destination, elf).unwrap();
}

fn main() {
    let package = Path::new("target/nft-review/package");
    fs::create_dir_all(package.join("src")).unwrap();
    fs::copy("src/contracts.cell", package.join("src/main.cell")).unwrap();
    for file in ["Cell.toml", "Cell.lock"] {
        fs::copy(Path::new("research/admission/package").join(file), package.join(file)).unwrap();
    }
    for name in ["issuer", "class", "nft"] {
        build(package, EntrySelection::Action(name.into()), &format!("target/nft-review/{name}-type"));
    }
}
