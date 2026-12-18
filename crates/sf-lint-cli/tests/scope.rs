//! ルールごとに「対象になる path」と「対象外の path」を対で固定する。
//!
//! 対象の取り違えは、ルールが静かに発火しなくなる最も気づきにくい壊れ方なので、
//! 対象・対象外を表で並べて確かめる。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use support::{diagnostics, hits};

fn manifest(name: &str, kind: &str) -> (String, String) {
    (
        format!("crates/{name}/Cargo.toml"),
        format!(
            "[package]\nname = \"{name}\"\n\n[package.metadata.snowfairy]\nkind = \"{kind}\"\n"
        ),
    )
}

/// `crate_name`（種別 `kind`）の `relative` に `source` を置いて、`rule` の違反数を返す。
fn count(rule: &str, crate_name: &str, kind: &str, relative: &str, source: &str) -> usize {
    let (manifest_path, text) = manifest(crate_name, kind);
    let path = format!("crates/{crate_name}/src/{relative}");
    let found = diagnostics(&[
        (manifest_path.as_str(), text.as_str()),
        (path.as_str(), source),
    ]);
    hits(&found, rule).len()
}

const PURITY: &str = "boundary_module_purity";

#[test]
fn purity_targets_standard_module_directories_and_files_only() {
    let io = "use std::fs::File;\n";
    for relative in [
        "model/a.rs",
        "port/a.rs",
        "service/a.rs",
        "state/a.rs",
        "view/a.rs",
        "tools/view/a.rs",
        "state.rs",
        "features/editor/model.rs",
    ] {
        assert_eq!(
            count(PURITY, "sf-editor", "feature", relative, io),
            1,
            "{relative}"
        );
    }
    for relative in [
        "adapter/a.rs",
        "wiring/a.rs",
        "lib.rs",
        "tools/a.rs",
        "viewer/a.rs",
        "states.rs",
        "state_view.rs",
    ] {
        assert_eq!(
            count(PURITY, "sf-editor", "feature", relative, io),
            0,
            "{relative}"
        );
    }
}

#[test]
fn purity_forbids_gpui_except_in_view() {
    let gpui = "use gpui::App;\n";
    for relative in [
        "model/a.rs",
        "port/a.rs",
        "service/a.rs",
        "state/a.rs",
        "adapter/a.rs",
    ] {
        assert_eq!(
            count(PURITY, "sf-app-shell", "app-shell", relative, gpui),
            1,
            "{relative}"
        );
    }
    for relative in ["view/a.rs", "wiring/a.rs", "lib.rs"] {
        assert_eq!(
            count(PURITY, "sf-app-shell", "app-shell", relative, gpui),
            0,
            "{relative}"
        );
    }
}

#[test]
fn purity_forbids_gpui_in_every_module_of_non_rendering_kinds() {
    let gpui = "use gpui::App;\n";
    for relative in [
        "model/a.rs",
        "state/a.rs",
        "view/a.rs",
        "lib.rs",
        "tools/a.rs",
    ] {
        assert_eq!(
            count(PURITY, "sf-editor", "feature", relative, gpui),
            1,
            "{relative}"
        );
        assert_eq!(
            count(PURITY, "sf-app-core", "app-core", relative, gpui),
            1,
            "{relative}"
        );
    }
}

#[test]
fn purity_treats_the_whole_app_kit_as_view() {
    let io = "use std::fs::File;\n";
    assert_eq!(count(PURITY, "sf-ui-kit", "app-kit", "button.rs", io), 1);
    assert_eq!(count(PURITY, "sf-app-core", "app-core", "button.rs", io), 0);
}

#[test]
fn purity_ignores_paths_outside_crates() {
    let found = diagnostics(&[("tools/view/a.rs", "use std::fs::File;\n")]);
    assert!(hits(&found, PURITY).is_empty());
}

#[test]
fn purity_names_the_innermost_module_and_suggests_renaming_overlapping_files() {
    let (manifest_path, text) = manifest("sf-app-workbench", "app-workbench");
    let found = diagnostics(&[
        (manifest_path.as_str(), text.as_str()),
        (
            "crates/sf-app-workbench/src/adapter/connection/state.rs",
            "use std::fs::File;\n",
        ),
        (
            "crates/sf-app-workbench/src/view/tests/state.rs",
            "use gpui::App;\n",
        ),
    ]);
    let found = hits(&found, PURITY);
    assert_eq!(found.len(), 2);
    for diagnostic in found {
        assert!(
            diagnostic.message.starts_with("`state` が"),
            "{}",
            diagnostic.message
        );
        assert!(
            diagnostic.hint.contains("役割で名付け直す"),
            "{}",
            diagnostic.hint
        );
    }
}

#[test]
fn purity_reports_glob_imports_and_hints() {
    let (manifest_path, text) = manifest("sf-editor", "feature");
    let found = diagnostics(&[
        (manifest_path.as_str(), text.as_str()),
        (
            "crates/sf-editor/src/view/list.rs",
            "use std::*;\n\nfn f(p: &str) {\n    fs::read(p).ok();\n}\n",
        ),
    ]);
    let found = hits(&found, PURITY);
    assert!(found.iter().any(|d| d.line == 1));
    assert!(found.iter().any(|d| d.line == 4));
    assert!(found.iter().all(|d| !d.hint.is_empty()));
}

const CROSS: &str = "feature_no_cross_use";

fn feature_pair(editor_manifest: &str, source: &str, other_kind: &str) -> usize {
    let (terminal_path, terminal) = manifest("sf-terminal", other_kind);
    let found = diagnostics(&[
        ("crates/sf-editor/Cargo.toml", editor_manifest),
        ("crates/sf-editor/src/lib.rs", source),
        (terminal_path.as_str(), terminal.as_str()),
    ]);
    hits(&found, CROSS).len()
}

#[test]
fn cross_use_applies_between_feature_kinds_only() {
    let editor = "[package]\nname = \"sf-editor\"\n\n[package.metadata.snowfairy]\nkind = \"feature\"\n\n[dependencies]\nsf-terminal = { path = \"../sf-terminal\" }\n";
    assert_eq!(feature_pair(editor, "", "feature"), 1);
    assert_eq!(feature_pair(editor, "", "contract"), 0);
    let plain =
        "[package]\nname = \"sf-editor\"\n\n[package.metadata.snowfairy]\nkind = \"feature\"\n";
    assert_eq!(
        feature_pair(plain, "use sf_terminal::state::Session;\n", "feature"),
        1
    );
    assert_eq!(
        feature_pair(plain, "use sf_terminal::Session;\n", "contract"),
        0
    );
    assert_eq!(feature_pair(plain, "use sf_protocol::X;\n", "feature"), 0);
}

#[test]
fn language_data_rule_targets_contract_kind_only() {
    let source = "fn p() { LocalePack::from_json(include_str!(\"ja-JP.json\"), &[]); }\n";
    let rule = "protocol_no_language_data";
    assert_eq!(count(rule, "sf-protocol", "contract", "lib.rs", source), 1);
    assert_eq!(count(rule, "sf-ui-kit", "app-kit", "lib.rs", source), 0);
    assert_eq!(count(rule, "sf-editor", "feature", "lib.rs", source), 0);
}

#[test]
fn purity_allows_io_types_outside_view() {
    let types = "use std::io::Error;\n";
    for relative in ["model/a.rs", "service/a.rs", "state/a.rs", "adapter/a.rs"] {
        assert_eq!(
            count(PURITY, "sf-editor", "feature", relative, types),
            0,
            "{relative}"
        );
    }
    assert_eq!(count(PURITY, "sf-editor", "feature", "view/a.rs", types), 1);
    let resource = "use std::process::Command;\n";
    assert_eq!(
        count(PURITY, "sf-editor", "feature", "state/a.rs", resource),
        1
    );
}

#[test]
fn purity_allows_net_value_types_but_not_sockets() {
    let value = "use std::net::{IpAddr, SocketAddr};\n";
    let socket = "use std::net::TcpListener;\n";
    assert_eq!(
        count(PURITY, "sf-editor", "feature", "model/a.rs", value),
        0
    );
    assert_eq!(
        count(PURITY, "sf-editor", "feature", "model/a.rs", socket),
        1
    );
}

#[test]
fn purity_help_names_the_destination_for_each_kind() {
    let help = |name: &str, kind: &str| {
        let (manifest_path, text) = manifest(name, kind);
        let path = format!("crates/{name}/src/state/a.rs");
        let found = diagnostics(&[
            (manifest_path.as_str(), text.as_str()),
            (path.as_str(), "use gpui::App;\n"),
        ]);
        let hits = hits(&found, PURITY);
        assert_eq!(hits.len(), 1, "{kind}");
        (hits[0].message.clone(), hits[0].hint.clone())
    };
    let (message, hint) = help("sf-editor", "feature");
    assert!(message.contains("`feature` 種別は描画しない"), "{message}");
    assert!(hint.contains("app-workbench"), "{hint}");
    let (_, hint) = help("sf-app-core", "app-core");
    assert!(hint.contains("app-shell"), "{hint}");
    let (_, hint) = help("sf-app-shell", "app-shell");
    assert!(hint.contains("view へ移す"), "{hint}");
}
