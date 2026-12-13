//! ルール実装（`src/<rule>.rs`）と理由カタログ（`docs/rules/<rule>.md`）の 1 対 1 整合を検査する。
//! 実装の登録（`lib.rs` の `mod` と `register_lints`）も同じ id で揃っていることを確かめる。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const SECTIONS: &[&str] = &["## What it does", "## Why", "## Bad", "## How to fix"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn stems(directory: &Path, extension: &str) -> BTreeSet<String> {
    fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.extension().is_some_and(|value| value == extension))
        .map(|path| {
            path.file_stem()
                .expect("file stem")
                .to_str()
                .expect("utf-8 file name")
                .to_string()
        })
        .filter(|stem| stem != "lib")
        .collect()
}

/// `src/` のうちルールではない共有 module。
const SHARED_MODULES: &[&str] = &["scope"];

/// `src/<rule>.rs` の module 名。file 名がそのまま lint の id になる。
fn implemented_rules() -> BTreeSet<String> {
    let mut rules = stems(&root().join("src"), "rs");
    rules.retain(|stem| !SHARED_MODULES.contains(&stem.as_str()));
    rules
}

fn documented_rules() -> BTreeSet<String> {
    stems(&root().join("docs/rules"), "md")
}

fn validate_catalog(id: &str) {
    let path = root().join("docs/rules").join(format!("{id}.md"));
    let text =
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let positions = SECTIONS
        .iter()
        .map(|section| {
            text.find(section)
                .unwrap_or_else(|| panic!("{}: `{section}` が無い", path.display()))
        })
        .collect::<Vec<_>>();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{}: 見出しの順序が違う",
        path.display()
    );
    for (index, section) in SECTIONS.iter().enumerate() {
        let start = positions[index] + section.len();
        let end = positions.get(index + 1).copied().unwrap_or(text.len());
        assert!(
            text[start..end].lines().any(|line| !line.trim().is_empty()),
            "{}: `{section}` の本文が空",
            path.display()
        );
    }
}

#[test]
fn every_rule_has_a_catalog() {
    for id in implemented_rules() {
        validate_catalog(&id);
    }
}

#[test]
fn every_catalog_has_a_rule() {
    assert_eq!(
        documented_rules(),
        implemented_rules(),
        "docs/rules と src/<rule>.rs が一致しない"
    );
}

#[test]
fn every_rule_is_registered_in_lib() {
    let lib = fs::read_to_string(root().join("src/lib.rs")).expect("src/lib.rs を読める");
    for id in implemented_rules() {
        let module = id.replace('-', "_");
        assert!(
            lib.contains(&format!("mod {module};")),
            "src/lib.rs に `mod {module};` が無い"
        );
        assert!(
            lib.contains(&format!("{module}::{}", module.to_uppercase())),
            "src/lib.rs の register_lints に {module} の lint が無い"
        );
    }
}
