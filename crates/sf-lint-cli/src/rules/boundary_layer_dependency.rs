//! crate の層の依存方向。
//!
//! 層は sf-lint-spec が `<領域>/<フォルダ名>` から決める。層を決められない crate は
//! 依存を検査できないため、それ自体を違反にする。

use regex::Regex;
use sf_lint_spec::{
    FEATURE_CRATES, HOST_CRATES, MODULE_LIMITED_DEPENDENCIES, Role, role_of_directory,
};

use crate::rules::{CheckContext, Rule, lex, util};
use crate::{CrateInfo, Diagnostic};

pub const ID: &str = "boundary_layer_dependency";

/// OS API を直接持たない Client 共通層が依存してはいけない package。
const OS_DEPENDENCIES: &[&str] = &["windows", "raw-window-handle"];
/// 画面を持たない層が依存してはいけない package。
const CLIENT_DEPENDENCIES: &[&str] = &["gpui", "gpui-pre", "rfd"];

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
            let Some(role) = role_of_directory(&krate.directory) else {
                diagnostics.push(Diagnostic::new(
                    ID,
                    &krate.manifest_path,
                    1,
                    1,
                    format!("未分類の workspace crate: {}", krate.directory),
                    "sf-lint-spec に役割を登録する",
                ));
                continue;
            };
            for dependency in &krate.dependencies {
                let name = dependency.name.as_str();
                let report = |message: String| {
                    Diagnostic::new(
                        ID,
                        &krate.manifest_path,
                        dependency.line,
                        1,
                        message,
                        "依存を逆向きにせず、共有する契約を下の層へ移して参照させる",
                    )
                };
                let Some(target) = members.iter().find(|member| member.name == name) else {
                    if is_os_free(role) && OS_DEPENDENCIES.contains(&name) {
                        diagnostics.push(report(format!(
                            "{} -> {name}: Client 共通基盤の OS 固有依存",
                            krate.name
                        )));
                    }
                    if is_headless(role) && CLIENT_DEPENDENCIES.contains(&name) {
                        diagnostics
                            .push(report(format!("{} -> {name}: Client 固有依存", krate.name)));
                    }
                    continue;
                };
                // Host 側の crate は機能 crate に依存してよい。ただし client 側の feature を
                // 引くと GPUI が Host に入るため、`default-features = false` を必須にする。
                if HOST_CRATES.contains(&krate.name.as_str()) && FEATURE_CRATES.contains(&name) {
                    if !dependency.disables_default_features {
                        diagnostics.push(Diagnostic::new(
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
                    continue;
                }
                let Some(target_role) = role_of_directory(&target.directory) else {
                    continue;
                };
                // 機能 crate は host 側の feature から Host の実装（infrastructure）を引く。
                // 既定 feature に混ぜると client のビルドへ Host の実装が入るため、
                // `optional = true` を必須にする。
                if FEATURE_CRATES.contains(&krate.name.as_str())
                    && target_role == Role::Infrastructure
                {
                    if !dependency.optional {
                        diagnostics.push(Diagnostic::new(
                            ID,
                            &krate.manifest_path,
                            dependency.line,
                            1,
                            format!(
                                "{} -> {name}: 機能 crate から infrastructure へは optional = true が必須",
                                krate.name
                            ),
                            "features の host だけで有効にする（optional = true）",
                        ));
                    }
                    continue;
                }
                if role.allowed_dependencies().contains(&target_role) {
                    continue;
                }
                let limited = MODULE_LIMITED_DEPENDENCIES
                    .iter()
                    .find(|(from, to, _)| *from == krate.name && *to == name);
                match limited {
                    Some((_, _, module)) => {
                        diagnostics.extend(module_references(context, krate, name, module));
                    }
                    None => diagnostics.push(report(format!(
                        "{} -> {name}: {} から {} への禁止依存",
                        krate.name,
                        role.name(),
                        target_role.name()
                    ))),
                }
            }
        }
        diagnostics
    }
}

const fn is_os_free(role: Role) -> bool {
    matches!(
        role,
        Role::SfWorkspace | Role::ClientState | Role::SfClient | Role::UiKit
    )
}

const fn is_headless(role: Role) -> bool {
    matches!(
        role,
        Role::Models
            | Role::Protocol
            | Role::SfClient
            | Role::Application
            | Role::Runtime
            | Role::Infrastructure
            | Role::Transport
            | Role::Host
            | Role::ClientState
            | Role::DesktopPersistence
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
