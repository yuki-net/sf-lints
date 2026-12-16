//! 各ルールが「違反を検出する」「準拠した入力を通す」ことを固定する。
//!
//! fixture はここで組み立てる。fixture が無いルールは、いずれ静かに発火しなくなる。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use sf_lint_cli::{SourceTree, run};
use support::{diagnostics, hits, write_files};
use tempfile::TempDir;

fn many_lines(count: usize) -> String {
    (0..count).map(|_| "// filler\n").collect()
}

#[test]
fn max_file_lines_flags_351_lines() {
    let diagnostics = diagnostics(&[("crates/sf-editor/src/lib.rs", &many_lines(351))]);
    let found = hits(&diagnostics, "common_max_file_lines");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "crates/sf-editor/src/lib.rs");
    assert_eq!(found[0].line, 351);
}

#[test]
fn max_file_lines_passes_350_lines() {
    let diagnostics = diagnostics(&[("crates/sf-editor/src/lib.rs", &many_lines(350))]);
    assert!(hits(&diagnostics, "common_max_file_lines").is_empty());
}

#[test]
fn orphan_file_and_directory_is_flagged() {
    let diagnostics = diagnostics(&[
        ("crates/sf-editor/src/state.rs", ""),
        ("crates/sf-editor/src/state/mod.rs", ""),
    ]);
    let found = hits(&diagnostics, "common_no_orphan_file_dir");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "crates/sf-editor/src/state.rs");
}

#[test]
fn single_module_representation_passes() {
    let diagnostics = diagnostics(&[("crates/sf-editor/src/state/mod.rs", "")]);
    assert!(hits(&diagnostics, "common_no_orphan_file_dir").is_empty());
}

#[test]
fn deep_super_is_flagged() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/state/mod.rs",
        "use super::super::other::Thing;\n",
    )]);
    let found = hits(&diagnostics, "common_no_deep_super");
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].line, found[0].column), (1, 5));
}

#[test]
fn grouped_deep_super_is_flagged() {
    let diagnostics = diagnostics(&[(
        "crates/sf-editor/src/state/mod.rs",
        "use super::{super::other::Thing, Local};\n",
    )]);
    assert_eq!(hits(&diagnostics, "common_no_deep_super").len(), 1);
}

#[test]
fn single_super_passes() {
    let diagnostics = diagnostics(&[("crates/sf-editor/src/state/mod.rs", "use super::Thing;\n")]);
    assert!(hits(&diagnostics, "common_no_deep_super").is_empty());
}

#[test]
fn workspace_dependency_inheritance_resolves_package_name() {
    let directory = TempDir::new().unwrap();
    write_files(
        directory.path(),
        &[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"crates/sf-protocol\", \"crates/sf-host\"]\n\n[workspace.dependencies]\nbackend = { package = \"sf-host\", path = \"crates/sf-host\" }\n",
            ),
            (
                "crates/sf-protocol/Cargo.toml",
                "[package]\nname = \"sf-protocol\"\nversion = \"0.1.0\"\n\n[package.metadata.snowfairy]\nkind = \"contract\"\n\n[dependencies]\nbackend = { workspace = true }\n",
            ),
            ("crates/sf-protocol/src/lib.rs", ""),
            (
                "crates/sf-host/Cargo.toml",
                "[package]\nname = \"sf-host\"\nversion = \"0.1.0\"\n\n[package.metadata.snowfairy]\nkind = \"host-composition\"\n",
            ),
            ("crates/sf-host/src/lib.rs", ""),
        ],
    );
    let workspace = SourceTree::load(directory.path()).unwrap();
    let diagnostics = run(&workspace).unwrap();
    let found = hits(&diagnostics, "boundary_layer_dependency");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 9);
}

#[test]
fn dependency_line_prefers_the_matching_table() {
    let manifest = "[package]\nname = \"sf-protocol\"\nversion = \"0.1.0\"\n\n[package.metadata.snowfairy]\nkind = \"contract\"\n\n[dev-dependencies]\nsf-host = { path = \"../sf-host\" }\n\n[dependencies]\nserde = \"1\"\nsf-host = { path = \"../sf-host\" }\n";
    let host = "[package]\nname = \"sf-host\"\nversion = \"0.1.0\"\n\n[package.metadata.snowfairy]\nkind = \"host-composition\"\n";
    let diagnostics = diagnostics(&[
        ("crates/sf-protocol/Cargo.toml", manifest),
        ("crates/sf-protocol/src/lib.rs", ""),
        ("crates/sf-host/Cargo.toml", host),
        ("crates/sf-host/src/lib.rs", ""),
    ]);
    let mut lines = hits(&diagnostics, "boundary_layer_dependency")
        .iter()
        .map(|diagnostic| diagnostic.line)
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, vec![9, 13]);
}
