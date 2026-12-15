//! crate の種別宣言と、標準モジュールの形。

use sf_lint_spec::kind::{Kind, ROOT_ENTRIES, module_rank};

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule};

pub const ID: &str = "common_crate_kind";

pub struct CrateKind;

pub static RULE: CrateKind = CrateKind;

impl Rule for CrateKind {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for krate in context.workspace.member_crates() {
            let Some(declared) = &krate.declared_kind else {
                diagnostics.push(Diagnostic::new(
                    ID,
                    &krate.manifest_path,
                    1,
                    1,
                    format!("{} に crate の種別が無い", krate.name),
                    format!(
                        "[package.metadata.snowfairy] に kind = \"...\" を書く（{}）",
                        Kind::names()
                    ),
                ));
                continue;
            };
            let Some(kind) = Kind::parse(&declared.value) else {
                diagnostics.push(Diagnostic::new(
                    ID,
                    &krate.manifest_path,
                    declared.line,
                    1,
                    format!("{}: 未知の種別 `{}`", krate.name, declared.value),
                    format!("次のどれかにする: {}", Kind::names()),
                ));
                continue;
            };
            if !kind.accepts_crate_name(&krate.name) {
                diagnostics.push(Diagnostic::new(
                    ID,
                    &krate.manifest_path,
                    declared.line,
                    1,
                    format!(
                        "{} は名前の接頭辞と種別 `{}` が合わない",
                        krate.name,
                        kind.name()
                    ),
                    "sf-host* は host-*、sf-app* は app-*、sf-extension* は extension-worker か contract、接頭辞なしは contract / feature / app-kit にする。名前が実態と違うなら crate を改名する",
                ));
            }
            if kind.enforces_module_shape() {
                diagnostics.extend(module_shape(context, krate.directory.as_str(), &krate.name));
            }
        }
        diagnostics
    }
}

/// `src/` 直下が標準モジュール（と crate の入口）だけであること。
fn module_shape(context: &CheckContext<'_>, directory: &str, name: &str) -> Vec<Diagnostic> {
    let prefix = format!("{directory}/src/");
    let mut seen = std::collections::BTreeSet::new();
    let mut diagnostics = Vec::new();
    let paths = context
        .workspace
        .files()
        .iter()
        .map(|file| file.relative())
        .collect::<std::collections::BTreeSet<_>>();
    for file in context.workspace.files() {
        let Some(rest) = file.relative().strip_prefix(&prefix) else {
            continue;
        };
        let top = rest.split('/').next().unwrap_or(rest);
        let stem = top.strip_suffix(".rs").unwrap_or(top);
        if module_rank(stem).is_some()
            || ROOT_ENTRIES.contains(&stem)
            || !seen.insert(stem.to_string())
        {
            continue;
        }
        // 入口のファイル（`<module>/mod.rs` か `<module>.rs`）で報告する。
        let entry = [
            format!("{prefix}{stem}/mod.rs"),
            format!("{prefix}{stem}.rs"),
        ]
        .into_iter()
        .find(|candidate| paths.contains(candidate.as_str()))
        .unwrap_or_else(|| file.relative().to_string());
        diagnostics.push(Diagnostic::new(
            ID,
            &entry,
            1,
            1,
            format!("{name} の `{stem}` は標準モジュールではない"),
            "model / port / service / adapter / state / view / wiring のどれかへ移す。責務が当てはまらないなら、その責務を持つ別の機能 crate に分ける",
        ));
    }
    diagnostics
}
