//! Desktop の Layout 契約。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use support::{diagnostics, hits};

const EDITOR_VIEW: &str = "crates/sf-editor/src/view/example.rs";
const WORKSPACE: &str = "crates/sf-workspace/src/layout.rs";

/// `crates/<name>/...` の crate を、機能 crate だけ `feature` 種別で宣言した manifest にする。
fn manifest_of(path: &str) -> Option<(String, String)> {
    let name = path.strip_prefix("crates/")?.split('/').next()?;
    let kind = if matches!(name, "sf-editor" | "sf-terminal" | "sf-files") {
        "\n[package.metadata.snowfairy]\nkind = \"feature\"\n"
    } else {
        ""
    };
    Some((
        format!("crates/{name}/Cargo.toml"),
        format!("[package]\nname = \"{name}\"\n{kind}"),
    ))
}

fn messages(path: &str, source: &str) -> String {
    let manifest = manifest_of(path);
    let mut files = vec![(path, source)];
    if let Some((manifest_path, text)) = &manifest {
        files.push((manifest_path.as_str(), text.as_str()));
    }
    let found = diagnostics(&files);
    hits(&found, "ui_desktop_layout_contract")
        .iter()
        .map(|diagnostic| diagnostic.message.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn flags(path: &str, source: &str, expected: &str) {
    let found = messages(path, source);
    assert!(found.contains(expected), "{source}: {found}");
}

fn passes(path: &str, source: &str) {
    assert_eq!(messages(path, source), "", "{source}");
}

#[test]
fn old_identifiers_are_rejected_outside_comments_and_strings() {
    for path in [EDITOR_VIEW, "crates/sf-app/src/desktop.rs"] {
        passes(
            path,
            "// TabGroupId was removed\nconst TEXT: &str = \"DropZone\";\n",
        );
        flags(path, "fn use_old(_: TabGroupId) {}\n", "TabGroupId");
    }
}

#[test]
fn features_cannot_reach_layout_internals() {
    flags(
        EDITOR_VIEW,
        "use crate::shell::panel_layout::PanelLayout;\n",
        "Feature",
    );
}

#[test]
fn features_cannot_read_viewport_or_user_agent() {
    passes(EDITOR_VIEW, "// viewport_size() は共通 wrapper を使う\n");
    for source in [
        "fn f(window: &Window) { window.viewport_size(); }\n",
        "fn f() -> String { navigator.userAgent.into() }\n",
    ] {
        flags(EDITOR_VIEW, source, "viewport");
    }
    flags(
        "crates/sf-terminal/src/view/mod.rs",
        "fn f(window: &Window) { window.viewport_size(); }\n",
        "viewport",
    );
}

#[test]
fn dialogs_are_rejected_from_features_and_root() {
    passes(EDITOR_VIEW, "// file_dialog() は client wrapper を使う\n");
    let source = "fn f(client: &Client) { client.editor.file_dialog(); }\n";
    flags(EDITOR_VIEW, source, "Dialog");
    flags("crates/sf-app/src/ui/root.rs", source, "Dialog");
}

#[test]
fn features_cannot_build_scroll_areas() {
    passes(
        EDITOR_VIEW,
        "// overflow_y_scroll() は scroll_viewport を使う\n",
    );
    for source in [
        "fn f() { div().overflow_y_scroll(); }\n",
        "fn f() { div().overflow_scroll(); }\n",
    ] {
        flags(EDITOR_VIEW, source, "scroll_viewport");
    }
}

#[test]
fn old_zone_apis_and_saved_names_are_rejected() {
    let legacy = "fn panel_position() {}\nconst ZONE: &str = \"left-panel\";";
    flags(WORKSPACE, legacy, "panel_position");
    flags(WORKSPACE, legacy, "left-panel");
    passes(
        WORKSPACE,
        "fn zone_position() {}\nconst ZONE: &str = \"left\";",
    );
    for name in [
        "open_panel",
        "close_panel",
        "request_panel_open_with_duration",
        "ToggleBottomPanel",
        "panel_contributions",
        "set_panel_active_view",
    ] {
        flags(
            WORKSPACE,
            &format!("fn {name}(zone: ZonePosition) {{}}"),
            name,
        );
    }
    passes(
        WORKSPACE,
        "fn close_panel(panel: PanelId) {} fn set_panel_open() {}",
    );
    passes(WORKSPACE, "// fn close_panel(zone: ZonePosition) {}\n");
    passes(WORKSPACE, "/* fn close_panel(zone: ZonePosition) {} */");
    passes(WORKSPACE, "// legacy value: \"left-panel\"");
}

#[test]
fn panel_host_cannot_keep_its_zone() {
    let source = "struct PanelHost { position: ZonePosition }";
    flags(WORKSPACE, source, "二重保持");
    passes(WORKSPACE, &format!("// {source}"));
}

#[test]
fn layout_modules_cannot_be_public() {
    flags(
        "crates/sf-workspace/src/lib.rs",
        "pub(crate) mod zone_policy;\n",
        "zone_policy",
    );
}
