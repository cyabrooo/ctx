//! Verifies the vendored grammars against `grammars/grammars.lock` and compiles them.
//! A single changed byte in a grammar fails the build: the parse result is part of
//! the determinism contract.

use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path, path::PathBuf};

fn walk(dir: &Path, root: &Path, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).expect("grammars/ is readable") {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(&path, root, out);
        } else {
            let rel = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            if rel != "grammars.lock" {
                out.insert(rel);
            }
        }
    }
}

fn main() {
    let root: PathBuf = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../grammars");
    println!("cargo:rerun-if-changed={}", root.display());

    let lock = fs::read_to_string(root.join("grammars.lock")).expect("grammars.lock");
    let mut present = BTreeSet::new();
    walk(&root, &root, &mut present);
    for line in lock.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let (want, file) = line.split_once("  ").expect("lock line: <sha256>  <path>");
        let bytes = fs::read(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(want, got, "grammar file {file} does not match grammars.lock");
        present.remove(file);
    }
    assert!(present.is_empty(), "files missing from grammars.lock: {present:?}");

    for (name, dir) in
        [("python", "python/src"), ("typescript", "typescript/typescript/src"), ("tsx", "typescript/tsx/src")]
    {
        let dir = root.join(dir);
        cc::Build::new()
            .std("c11")
            .include(&dir)
            .file(dir.join("parser.c"))
            .file(dir.join("scanner.c"))
            .warnings(false)
            .opt_level(2)
            .compile(&format!("ctx-grammar-{name}"));
    }
}
