//! crate（統合 crate では module）をまたぐ同名の公開型の禁止。

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::rules::{CheckContext, Rule, util};
use crate::{Diagnostic, SourceTree};

pub const ID: &str = "common_no_duplicate_type_name";

// インデントされた mod 内の定義も検査する。
#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
static PUBLIC_TYPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*pub[ \t]+(?:struct|enum|trait)[ \t]+([A-Za-z_][A-Za-z0-9_]*)")
        .expect("固定の正規表現")
});

pub struct NoDuplicateTypeName;

pub static RULE: NoDuplicateTypeName = NoDuplicateTypeName;

/// 定義箇所の表記と、最初に見つけた位置。
type Scopes = BTreeMap<String, (String, usize)>;

impl Rule for NoDuplicateTypeName {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut found: BTreeMap<&str, Scopes> = BTreeMap::new();
        for file in context.workspace.code_files() {
            let path = file.relative();
            if !util::is_rust(path) {
                continue;
            }
            let scope = definition_scope(context.workspace, path);
            for name in PUBLIC_TYPE
                .captures_iter(file.text())
                .filter_map(|captures| captures.get(1))
            {
                let line = file.text()[..name.start()].matches('\n').count() + 1;
                found
                    .entry(name.as_str())
                    .or_default()
                    .entry(scope.clone())
                    .or_insert_with(|| (path.to_string(), line));
            }
        }
        found
            .into_iter()
            .filter(|(_, scopes)| scopes.len() > 1)
            .filter_map(|(name, scopes)| {
                let listed = scopes.keys().cloned().collect::<Vec<_>>().join(", ");
                let (path, line) = scopes.values().next_back()?;
                Some(Diagnostic::new(
                    ID,
                    path,
                    *line,
                    1,
                    format!("公開型 {name} が複数の定義箇所で定義されている: {listed}"),
                    "どちらかの型を、役割が分かる別の名前にする",
                ))
            })
            .collect()
    }
}

/// 公開型の定義箇所。crate は package 名で区別し（ディレクトリ名は重複し得る）、
/// 統合 crate だけ crate 内の module まで区別する。
fn definition_scope(workspace: &SourceTree, path: &str) -> String {
    let Some((directory, name)) = workspace.package_of(path) else {
        return path
            .rsplit_once('/')
            .map_or("", |(parent, _)| parent)
            .to_string();
    };
    let scoped = workspace
        .crate_of(path)
        .and_then(|krate| krate.kind())
        .is_some_and(|kind| kind.scopes_type_names_by_module());
    if !scoped {
        return name.to_string();
    }
    let source = if directory.is_empty() {
        "src/".to_string()
    } else {
        format!("{directory}/src/")
    };
    let Some(module) = path
        .strip_prefix(&source)
        .and_then(|relative| relative.strip_suffix(".rs"))
    else {
        return name.to_string();
    };
    let mut parts = module.split('/').collect::<Vec<_>>();
    if parts.last() == Some(&"mod") {
        parts.pop();
    }
    if parts.first() == Some(&"lib") {
        parts.remove(0);
    }
    std::iter::once(name)
        .chain(parts)
        .collect::<Vec<_>>()
        .join("::")
}
