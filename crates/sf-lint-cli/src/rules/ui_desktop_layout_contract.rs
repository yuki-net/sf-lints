//! Desktop の Layout 契約（旧 API・Layout 内部表現・Feature 境界）。
//!
//! コメントと文字列リテラルは履歴や文言を含み得るため、識別子の検査はコードだけを対象にする。

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use sf_lint_spec::kind::Kind;

use crate::rules::{CheckContext, Rule, lex, util};
use crate::{Diagnostic, SourceFile};

pub const ID: &str = "ui_desktop_layout_contract";

/// 検査するリポジトリ直下のディレクトリ。
const SOURCES: &[&str] = &["apps", "crates", "tools", "external-extensions"];

const OLD_IDENTIFIERS: &[&str] = &[
    "DropZone",
    "LayoutNode",
    "PanelPosition",
    "SplitDirection",
    "TabGroup",
    "TabGroupId",
    "ToggleBottomPanel",
    "close_panel_tab_in_group",
    "focused_group",
    "group_bounds",
    "group_for_tab",
    "has_variable_splits",
    "leaf_group_ids",
    "open_group_tab",
    "panel_position",
    "panel_position_name",
    "request_panel_open",
    "select_panel_tab_in_group",
    "source_group",
    "toggle_bottom_panel",
    "toggle_panel",
    "transfer_tab_to_group",
];

const OLD_ZONE_METHODS: &[&str] = &[
    "close_panel",
    "open_panel",
    "panel_contributions",
    "request_panel_open_with_duration",
    "set_panel_active_view",
];

const LAYOUT_INTERNALS: &[&str] = &["Arrangement", "PanelLayout", "ZonePolicy"];

const OLD_ZONE_NAMES: &[&str] = &["main-panel", "left-panel", "right-panel", "bottom-panel"];

#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("固定の正規表現")
}

static IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z_][A-Za-z_0-9]*"));
static ZONE_METHOD: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        r"\bfn\s+({})\s*\([^)]*\bZonePosition\b",
        OLD_ZONE_METHODS.join("|")
    ))
});
static PANEL_HOST: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\bstruct\s+PanelHost\s*\{[^}]*\bposition\s*:"));
static VIEWPORT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\bviewport_size\s*\(|\buser_agent\b|navigator\.userAgent"));
static FILE_DIALOG: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bfile_dialog\s*\(\s*\)"));
static SCROLL: LazyLock<Regex> = LazyLock::new(|| pattern(r"\.overflow_(y_)?scroll\s*\(\s*\)"));
static PUBLIC_MODULE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"\bpub\s*(?:\([^)]*\))?\s+mod\s+(panel_layout|zone_policy|zone)\s*;")
});

pub struct DesktopLayoutContract;

pub static RULE: DesktopLayoutContract = DesktopLayoutContract;

impl Rule for DesktopLayoutContract {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        context
            .workspace
            .code_files()
            .iter()
            .filter(|file| {
                util::is_rust(file.relative())
                    && SOURCES
                        .iter()
                        .any(|directory| util::under(file.relative(), directory))
            })
            .flat_map(|file| check_file(context, file))
            .collect()
    }
}

fn check_file(context: &CheckContext<'_>, file: &SourceFile) -> Vec<Diagnostic> {
    let path = file.relative();
    let code = lex::code_only(file.text());
    let identifiers = IDENTIFIER
        .find_iter(&code)
        .map(|found| found.as_str())
        .collect::<BTreeSet<_>>();
    // 文字列リテラルの中身も見る検査はこちらを使う。
    let text = lex::without_comments(file.text());
    let feature = is_feature(context, path);
    let rooted = format!("/{path}");
    let uses_internals = LAYOUT_INTERNALS
        .iter()
        .any(|name| identifiers.contains(name));

    let mut messages = Vec::new();
    for name in OLD_IDENTIFIERS {
        if identifiers.contains(name) {
            messages.push(format!("旧 Desktop Layout 識別子 {name}"));
        }
    }
    for found in ZONE_METHOD.captures_iter(&text) {
        messages.push(format!("Zone 操作の旧 Panel 名 {}", &found[1]));
    }
    if PANEL_HOST.is_match(&text) {
        messages.push("PanelHost への Zone 所属の二重保持は禁止".to_string());
    }
    if feature {
        if uses_internals {
            messages.push("Feature から Layout 内部表現へ依存".to_string());
        }
        if VIEWPORT.is_match(&text) {
            messages.push(
                "Feature から viewport・user-agent へ依存（共通 wrapper を使う）".to_string(),
            );
        }
        if SCROLL.is_match(&text) {
            messages.push("Feature がスクロールを直接組む（scroll_viewport を使う）".to_string());
        }
    }
    if (feature || rooted.ends_with("/root.rs")) && FILE_DIALOG.is_match(&text) {
        messages.push("Dialog を直接呼ぶ（DocumentClient の wrapper を使う）".to_string());
    }
    if rooted.contains("/shell/main/") && uses_internals {
        messages.push("描画・操作から Layout 内部表現へ依存".to_string());
    }
    let persists_zone = ((rooted.contains("/shell/") || rooted.contains("/sf-workspace/"))
        && !rooted.contains("/main/header/"))
        || rooted.ends_with("/client_state/mod.rs");
    if persists_zone {
        for name in OLD_ZONE_NAMES {
            if text.contains(&format!("\"{name}\"")) {
                messages.push(format!("旧 Zone 保存識別子 {name}"));
            }
        }
    }
    if path == "crates/sf-workspace/src/lib.rs" {
        for found in PUBLIC_MODULE.captures_iter(&text) {
            messages.push(format!("{} の公開は禁止", &found[1]));
        }
    }
    messages
        .into_iter()
        .map(|message| {
            Diagnostic::new(
                ID,
                path,
                1,
                1,
                message,
                "旧 API は共通 Layout API へ、Feature の共通操作は client 側の wrapper へ寄せる",
            )
        })
        .collect()
}

/// Feature 実装の path か。`external-extensions/*-ui` と機能 crate の view 層を含む。
fn is_feature(context: &CheckContext<'_>, path: &str) -> bool {
    if format!("/{path}").contains("/features/") {
        return true;
    }
    let parts = path.split('/').collect::<Vec<_>>();
    match parts.as_slice() {
        ["external-extensions", name, ..] => name.ends_with("-ui"),
        ["crates", _, "src", rest @ ..] => {
            rest.contains(&"view")
                && context
                    .workspace
                    .crate_of(path)
                    .is_some_and(|krate| krate.kind() == Some(Kind::Feature))
        }
        _ => false,
    }
}
