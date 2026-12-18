//! `#[path]` による module の読み込みの禁止。

use std::sync::LazyLock;

use regex::Regex;

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, util};

pub const ID: &str = "common_no_path_attribute";

#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
static PATH_ATTRIBUTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"#\s*\[\s*path\s*=\s*"([^"]*)""#).expect("固定の正規表現"));

#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
static MOD_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bmod\s+([A-Za-z_][A-Za-z0-9_]*)").expect("固定の正規表現"));

/// 別ファイルの子 module 宣言（`mod x;`）。`#[path]` で読まれたファイルは自分のディレクトリを持つため、
/// `#[path]` を消すと子の置き場所が変わる。
#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
static CHILD_MODULE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+[A-Za-z_][A-Za-z0-9_]*\s*;")
        .expect("固定の正規表現")
});

pub struct NoPathAttribute;

pub static RULE: NoPathAttribute = NoPathAttribute;

impl Rule for NoPathAttribute {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.code_files() {
            if !util::is_rust(file.relative()) {
                continue;
            }
            let lines = file.text().lines().collect::<Vec<_>>();
            for (index, line) in lines.iter().enumerate() {
                let Some(value) = PATH_ATTRIBUTE.captures(line).and_then(|found| found.get(1))
                else {
                    continue;
                };
                let value = value.as_str().replace('\\', "/");
                let module = lines[index..]
                    .iter()
                    .take(4)
                    .find_map(|next| MOD_NAME.captures(next).and_then(|found| found.get(1)))
                    .map(|found| found.as_str());
                let target = format!(
                    "{}/{value}",
                    file.relative()
                        .rsplit_once('/')
                        .map_or("", |(parent, _)| parent)
                );
                let has_children = context.workspace.files().iter().any(|other| {
                    other.relative() == target
                        && other.text().lines().any(|next| CHILD_MODULE.is_match(next))
                });
                let (message, mut hint) = describe(file.relative(), &value, module);
                if has_children && !value.ends_with("mod.rs") && !value.contains("..") {
                    hint.push_str(&format!(
                        "。`{value}` は子 module を持つので、`{}/mod.rs` へ移して子のファイルも同じディレクトリへ入れる",
                        value.trim_end_matches(".rs")
                    ));
                }
                diagnostics.push(Diagnostic::new(
                    ID,
                    file.relative(),
                    index + 1,
                    1,
                    message,
                    hint,
                ));
            }
        }
        diagnostics
    }
}

/// `mod x;` が `x.rs` / `x/mod.rs` を同じディレクトリから読むファイル（crate root と `mod.rs`）か。
fn owns_directory(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let file = parts.next().unwrap_or_default();
    let parent = parts.next().unwrap_or_default();
    matches!(file, "mod.rs" | "lib.rs" | "main.rs" | "build.rs")
        || matches!(parent, "tests" | "examples" | "benches" | "bin")
}

fn describe(path: &str, value: &str, module: Option<&str>) -> (String, String) {
    if value.split('/').any(|part| part == "..") {
        return (
            format!("crate 外への #[path] 参照（{value}）"),
            "他 crate のソースは #[path] で読まず、crate として接続する".to_owned(),
        );
    }
    let default = module.is_some_and(|module| {
        owns_directory(path)
            && (value == format!("{module}.rs") || value == format!("{module}/mod.rs"))
    });
    match module {
        Some(module) if default => (
            format!("#[path] が既定の場所（{value}）を指している"),
            format!(
                "#[path] を消す（`mod {module};` だけで `{module}.rs` か `{module}/mod.rs` が読まれる）"
            ),
        ),
        Some(module) => (
            format!("#[path] で `{value}` を `mod {module}` として読んでいる"),
            format!(
                "ファイルを `mod {module};` の既定の場所（`{module}.rs` か `{module}/mod.rs`）へ移すか、module 名をファイルの場所に合わせる"
            ),
        ),
        None => (
            format!("#[path] で `{value}` を読んでいる"),
            "ファイルを module 名どおりの場所へ移し、#[path] を消す".to_owned(),
        ),
    }
}
