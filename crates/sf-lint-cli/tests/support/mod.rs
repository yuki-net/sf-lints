//! ルールの検査に使う一時ディレクトリの組み立て。
//!
#![allow(dead_code, reason = "テストの binary ごとに使う関数が違う")]

use std::fs;
use std::path::Path;

use sf_lint_cli::{Diagnostic, SourceTree, run};
use tempfile::TempDir;

pub fn diagnostics(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let directory = TempDir::new().unwrap();
    write_files(directory.path(), files);
    let workspace = SourceTree::load(directory.path()).unwrap();
    run(&workspace).unwrap()
}

pub fn write_files(root: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

pub fn hits<'a>(diagnostics: &'a [Diagnostic], rule: &str) -> Vec<&'a Diagnostic> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.rule == rule)
        .collect()
}

/// 依存先だけを持つ crate の manifest。
pub fn manifest(name: &str, dependencies: &[&str]) -> String {
    let dependencies = dependencies
        .iter()
        .map(|dependency| format!("{dependency} = \"1\"\n"))
        .collect::<String>();
    format!("[package]\nname = \"{name}\"\n\n[dependencies]\n{dependencies}")
}
