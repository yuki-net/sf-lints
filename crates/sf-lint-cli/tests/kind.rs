//! crate の種別宣言・標準モジュールの形・参照方向・意味の無い名前。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use support::{diagnostics, hits};

fn manifest(name: &str, kind: Option<&str>) -> String {
    match kind {
        Some(kind) => format!(
            "[package]\nname = \"{name}\"\n\n[package.metadata.snowfairy]\nkind = \"{kind}\"\n"
        ),
        None => format!("[package]\nname = \"{name}\"\n"),
    }
}

fn run(rule: &str, files: &[(&str, &str)]) -> Vec<(String, String, usize)> {
    hits(&diagnostics(files), rule)
        .iter()
        .map(|d| (d.message.clone(), d.hint.clone(), d.line))
        .collect()
}

fn kind_hits(name: &str, kind: Option<&str>, sources: &[&str]) -> Vec<(String, String, usize)> {
    let manifest_path = format!("crates/{name}/Cargo.toml");
    let manifest = manifest(name, kind);
    let paths = sources
        .iter()
        .map(|source| format!("crates/{name}/src/{source}"))
        .collect::<Vec<_>>();
    let mut files = vec![(manifest_path.as_str(), manifest.as_str())];
    files.extend(paths.iter().map(|path| (path.as_str(), "")));
    run("common_crate_kind", &files)
}

#[test]
fn a_declared_kind_that_matches_the_name_passes() {
    for (name, kind) in [
        ("sf-protocol", "contract"),
        ("sf-terminal", "feature"),
        ("sf-host-runtime", "host-runtime"),
        ("sf-host", "host-composition"),
        ("sf-app-shell", "app-shell"),
        ("sf-ui-kit", "app-kit"),
        ("sf-extension-worker", "extension-worker"),
    ] {
        assert!(
            kind_hits(name, Some(kind), &["lib.rs"]).is_empty(),
            "{name}"
        );
    }
}

#[test]
fn missing_unknown_and_mismatched_kinds_are_flagged_with_a_fix() {
    let missing = kind_hits("sf-terminal", None, &["lib.rs"]);
    assert_eq!(missing.len(), 1);
    assert!(missing[0].1.contains("kind = "), "{missing:?}");
    assert!(missing[0].1.contains("host-runtime"), "{missing:?}");

    let unknown = kind_hits("sf-terminal", Some("ui"), &["lib.rs"]);
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].2, 5);
    assert!(unknown[0].0.contains("未知の種別"));

    for (name, kind) in [
        ("sf-host-remote", "app-entry"),
        ("sf-app-shell", "host-infra"),
        ("sf-terminal", "host-runtime"),
        ("sf-extension-worker", "feature"),
    ] {
        let mismatch = kind_hits(name, Some(kind), &["lib.rs"]);
        assert_eq!(mismatch.len(), 1, "{name}");
        assert!(
            mismatch[0].0.contains("接頭辞と種別が合わない") || mismatch[0].0.contains("合わない")
        );
    }
}

#[test]
fn feature_crates_keep_the_standard_modules() {
    let ok = kind_hits(
        "sf-terminal",
        Some("feature"),
        &[
            "lib.rs",
            "model/mod.rs",
            "service/mod.rs",
            "adapter/mod.rs",
            "state/mod.rs",
            "view/mod.rs",
        ],
    );
    assert!(ok.is_empty(), "{ok:?}");
    let bad = kind_hits(
        "sf-terminal",
        Some("feature"),
        &["lib.rs", "engine/mod.rs", "engine/a.rs", "misc.rs"],
    );
    assert_eq!(bad.len(), 2, "{bad:?}");
    assert!(bad[0].1.contains("model / port / service"));
    // 標準形を強制しない種別（extension-worker など）は、今のモジュール構成のままでよい。
    assert!(
        kind_hits(
            "sf-extension-worker",
            Some("extension-worker"),
            &["lib.rs", "startup.rs"]
        )
        .is_empty()
    );
    assert_eq!(
        kind_hits("sf-app-shell", Some("app-shell"), &["lib.rs", "startup.rs"]).len(),
        1
    );
}

fn direction(own: &str, source: &str) -> Vec<(String, String, usize)> {
    let manifest = manifest("sf-files", Some("feature"));
    let path = format!("crates/sf-files/src/{own}/mod.rs");
    run(
        "boundary_module_direction",
        &[("crates/sf-files/Cargo.toml", &manifest), (&path, source)],
    )
}

#[test]
fn modules_reference_only_lower_layers() {
    assert!(direction("view", "use crate::state::Selection;\nuse crate::model::Row;\nfn f() { crate::service::run(); }\n").is_empty());
    assert!(direction("state", "use crate::state::other::X;\n").is_empty());
    assert!(direction("model", "use std::fmt;\n").is_empty());

    let up = direction("model", "use crate::view::Row;\n");
    assert_eq!(up.len(), 1);
    assert!(up[0].0.contains("`model` から `view`"));
    assert!(up[0].1.contains("`model`"));

    let service_up = direction("service", "use crate::view::Row;\n");
    assert!(service_up[0].1.contains("model / port / service"));

    let siblings = direction("state", "fn f() { crate::adapter::open(); }\n");
    assert_eq!(siblings.len(), 1, "{siblings:?}");

    let group = direction("service", "use crate::{model::A, view::B};\n");
    assert_eq!(group.len(), 1);
    assert_eq!(group[0].2, 1);
}

#[test]
fn direction_is_not_checked_for_other_kinds_or_files_outside_the_modules() {
    let worker = manifest("sf-extension-worker", Some("extension-worker"));
    let none = run(
        "boundary_module_direction",
        &[
            ("crates/sf-extension-worker/Cargo.toml", &worker),
            (
                "crates/sf-extension-worker/src/model/mod.rs",
                "use crate::view::A;\n",
            ),
        ],
    );
    assert!(none.is_empty());
    let feature = manifest("sf-files", Some("feature"));
    let root = run(
        "boundary_module_direction",
        &[
            ("crates/sf-files/Cargo.toml", &feature),
            ("crates/sf-files/src/lib.rs", "use crate::view::A;\n"),
        ],
    );
    assert!(root.is_empty());
}

fn split(path: &str) -> Vec<(String, String, usize)> {
    run("common_no_mechanical_split", &[(path, "")])
}

#[test]
fn mechanical_file_names_are_flagged_with_a_fix() {
    for path in [
        "crates/sf-app-workbench/src/ui/features/settings/part1.rs",
        "crates/a/src/utils.rs",
        "crates/a/src/helpers.rs",
        "crates/a/src/rest.rs",
        "crates/a/src/window_part3.rs",
    ] {
        let found = split(path);
        assert_eq!(found.len(), 1, "{path}");
        assert!(found[0].1.contains("責務"), "{found:?}");
    }
    for path in [
        "crates/a/src/partition.rs",
        "crates/a/src/settings_form.rs",
        "crates/a/src/selection.rs",
    ] {
        assert!(split(path).is_empty(), "{path}");
    }
}

#[test]
fn every_diagnostic_carries_a_non_empty_fix() {
    let files = [
        (
            "crates/sf-terminal/Cargo.toml",
            "[package]\nname = \"sf-terminal\"\n",
        ),
        ("crates/sf-terminal/src/part1.rs", "use crate::view::A;\n"),
    ];
    let all = diagnostics(&files);
    assert!(!all.is_empty());
    for diagnostic in &all {
        assert!(!diagnostic.hint.trim().is_empty(), "{}", diagnostic.rule);
    }
}

#[test]
fn host_runtime_must_use_standard_modules() {
    let found = kind_hits(
        "sf-host-runtime",
        Some("host-runtime"),
        &["lib.rs", "domain/mod.rs"],
    );
    assert_eq!(found.len(), 1);
    let none = kind_hits(
        "sf-host-runtime",
        Some("host-runtime"),
        &["lib.rs", "model/mod.rs"],
    );
    assert!(none.is_empty());
    let infra = kind_hits(
        "sf-host-platform",
        Some("host-infra"),
        &["lib.rs", "domain/mod.rs"],
    );
    assert_eq!(infra.len(), 1);
    let transport = kind_hits(
        "sf-host-web",
        Some("host-transport"),
        &["lib.rs", "domain/mod.rs"],
    );
    assert_eq!(transport.len(), 1);
    let composition = kind_hits(
        "sf-host",
        Some("host-composition"),
        &["lib.rs", "domain/mod.rs"],
    );
    assert_eq!(composition.len(), 1);
}
