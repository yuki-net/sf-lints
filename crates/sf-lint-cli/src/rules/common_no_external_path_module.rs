//! crate 外のソースを `#[path]` で読み込む参照の禁止。

use std::sync::LazyLock;

use regex::Regex;

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, util};

pub const ID: &str = "common_no_external_path_module";

#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
static PATH_ATTRIBUTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"#\s*\[\s*path\s*=\s*"([^"]*)""#).expect("固定の正規表現"));

pub struct NoExternalPathModule;

pub static RULE: NoExternalPathModule = NoExternalPathModule;

impl Rule for NoExternalPathModule {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.code_files() {
            if !util::is_rust(file.relative()) {
                continue;
            }
            for (index, line) in file.text().lines().enumerate() {
                let Some(value) = PATH_ATTRIBUTE.captures(line).and_then(|found| found.get(1))
                else {
                    continue;
                };
                // 同じ crate 内の振り分け（`..` を含まない path）は許す。
                if !value
                    .as_str()
                    .replace('\\', "/")
                    .split('/')
                    .any(|part| part == "..")
                {
                    continue;
                }
                diagnostics.push(Diagnostic::new(
                    ID,
                    file.relative(),
                    index + 1,
                    1,
                    format!("crate 外への #[path] 参照（{}）", value.as_str()),
                    "他 crate のソースは #[path] で読まず、crate として接続する",
                ));
            }
        }
        diagnostics
    }
}
