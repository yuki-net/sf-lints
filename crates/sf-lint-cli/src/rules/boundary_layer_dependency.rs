//! crate 間の依存方向。
//!
//! 種別は各 crate の `[package.metadata.snowfairy] kind` が宣言する（宣言の欠落や不正は
//! `common_crate_kind` が報告する）。ここは種別と許可表だけを引き、crate 名の一覧は持たない。

use regex::Regex;
use sf_lint_spec::kind::Kind;

use crate::rules::{CheckContext, Rule, lex, util};
use crate::{CrateInfo, Diagnostic};

pub const ID: &str = "boundary_layer_dependency";

/// OS API を直接持たない Client 共通層が依存してはいけない package。
const OS_DEPENDENCIES: &[&str] = &["windows", "raw-window-handle"];
/// 画面を持たない層が依存してはいけない package。
const CLIENT_DEPENDENCIES: &[&str] = &["gpui", "gpui-pre", "rfd"];
/// launcher が契約 crate から参照してよい module。表示名・保存先だけを共有する。
const LAUNCHER_CONTRACT_MODULE: &str = "app_identity";

pub struct LayerDependency;

pub static RULE: LayerDependency = LayerDependency;

impl Rule for LayerDependency {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let members = context.workspace.member_crates().collect::<Vec<_>>();
        let mut diagnostics = Vec::new();
        for krate in &members {
            let Some(kind) = krate.kind() else {
                continue;
            };
            for dependency in &krate.dependencies {
                let name = dependency.name.as_str();
                let Some(target) = members.iter().find(|member| member.name == name) else {
                    diagnostics.extend(external(krate, kind, dependency.line, name));
                    continue;
                };
                let Some(target_kind) = target.kind() else {
                    continue;
                };
                diagnostics.extend(feature_edge(krate, kind, target_kind, dependency, name));
                if kind.allowed_dependencies().contains(&target_kind) {
                    if kind == Kind::AppLauncher && target_kind == Kind::Contract {
                        diagnostics.extend(module_references(
                            context,
                            krate,
                            name,
                            LAUNCHER_CONTRACT_MODULE,
                        ));
                    }
                    continue;
                }
                // 描画しない種別が描画する種別へ依存したときは、描画の移し先を案内する。
                let advice = match kind.gpui_destination() {
                    Some(destination) if target_kind.renders() => destination,
                    _ => "共有する契約は contract へ下ろし、束ねる部分は組み立て側の crate へ置く",
                };
                diagnostics.push(Diagnostic::new(
                    ID,
                    &krate.manifest_path,
                    dependency.line,
                    1,
                    format!(
                        "{} -> {name}: {} から {} への禁止依存",
                        krate.name,
                        kind.name(),
                        target_kind.name()
                    ),
                    format!(
                        "種別を書き換えて通さない。{advice}（{} が依存できるのは {}）",
                        kind.name(),
                        allowed_names(kind)
                    ),
                ));
            }
        }
        diagnostics
    }
}

fn allowed_names(kind: Kind) -> String {
    kind.allowed_dependencies()
        .iter()
        .map(|allowed| allowed.name())
        .collect::<Vec<_>>()
        .join(" / ")
}

/// workspace 外の package への依存。画面や OS を持たない層へ持ち込ませない。
fn external(krate: &CrateInfo, kind: Kind, line: usize, name: &str) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let report = |message: String, hint: &str| {
        Diagnostic::new(ID, &krate.manifest_path, line, 1, message, hint)
    };
    if is_os_free(kind) && OS_DEPENDENCIES.contains(&name) {
        found.push(report(
            format!("{} -> {name}: Client 共通基盤の OS 固有依存", krate.name),
            "その依存を使う層（app 側）へ処理を移し、この層は contract 経由で値だけを受け取る",
        ));
    }
    if let Some(destination) = kind.gpui_destination()
        && CLIENT_DEPENDENCIES.contains(&name)
    {
        found.push(report(
            format!(
                "{} -> {name}: `{}` 種別は描画しないので、画面側の package `{name}` に依存できない",
                krate.name,
                kind.name()
            ),
            destination,
        ));
    }
    found
}

/// 機能 crate をまたぐ辺の条件。client 側の feature を Host へ持ち込まない。
fn feature_edge(
    krate: &CrateInfo,
    kind: Kind,
    target: Kind,
    dependency: &crate::Dependency,
    name: &str,
) -> Option<Diagnostic> {
    if is_host(kind) && target == Kind::Feature && !dependency.disables_default_features {
        return Some(Diagnostic::new(
            ID,
            &krate.manifest_path,
            dependency.line,
            1,
            format!(
                "{} -> {name}: Host 側から機能 crate へは default-features = false が必須",
                krate.name
            ),
            "default-features = false, features = [\"host\"] で依存する",
        ));
    }
    if kind == Kind::Feature && target == Kind::HostInfra && !dependency.optional {
        return Some(Diagnostic::new(
            ID,
            &krate.manifest_path,
            dependency.line,
            1,
            format!(
                "{} -> {name}: 機能 crate から host-infra へは optional = true が必須",
                krate.name
            ),
            "features の host だけで有効にする（optional = true）",
        ));
    }
    None
}

const fn is_host(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::HostRuntime | Kind::HostInfra | Kind::HostTransport | Kind::HostComposition
    )
}

const fn is_os_free(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::AppShell | Kind::AppCore | Kind::AppKit | Kind::Client
    )
}

/// 参照を限定した依存で、許可した module 以外を参照していないかを調べる。
/// `target::module` の形と `use target as alias` の別名を対象にする。
fn module_references(
    context: &CheckContext<'_>,
    krate: &CrateInfo,
    target: &str,
    module: &str,
) -> Vec<Diagnostic> {
    let identifier = target.replace('-', "_");
    let mut diagnostics = Vec::new();
    for file in context.workspace.code_files() {
        let path = file.relative();
        if !util::is_rust(path) || !util::under(path, &krate.directory) {
            continue;
        }
        let code = lex::code_only(file.text());
        let mut aliases = vec![identifier.clone()];
        if let Ok(renamed) = Regex::new(&format!(
            r"\buse\s+{identifier}\s+as\s+([A-Za-z_][A-Za-z0-9_]*)"
        )) {
            aliases.extend(
                renamed
                    .captures_iter(&code)
                    .map(|found| found[1].to_string()),
            );
        }
        for alias in aliases {
            let Ok(reference) = Regex::new(&format!(r"\b{alias}\s*::\s*([A-Za-z_][A-Za-z0-9_:]*)"))
            else {
                continue;
            };
            for found in reference.captures_iter(&code) {
                let used = found[1].trim_end_matches(':');
                if used == module || used.starts_with(&format!("{module}::")) {
                    continue;
                }
                let offset = found.get(0).map_or(0, |matched| matched.start());
                diagnostics.push(Diagnostic::new(
                    ID,
                    path,
                    code[..offset].matches('\n').count() + 1,
                    1,
                    format!(
                        "{} は {target}::{module} だけを参照できる（{target}::{used} を参照している）",
                        krate.name
                    ),
                    "必要な値を許可した module へ移すか、依存をやめる",
                ));
            }
        }
    }
    diagnostics
}
