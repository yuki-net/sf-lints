//! `include!` でソースを貼り込む分割の禁止。

use std::sync::LazyLock;

use regex::Regex;

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, lex, util};

pub const ID: &str = "common_no_include_source";

#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
static INCLUDE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\binclude\s*!\s*[(\[{]").expect("固定の正規表現"));

#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
static GENERATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\binclude\s*!\s*[(\[{]\s*concat\s*!\s*[(\[{]\s*env\s*!\s*[(\[{]\s*"OUT_DIR""#)
        .expect("固定の正規表現")
});

/// `include!` の引数が複数行に渡っても、build.rs の生成物かを見分けられる行数。
const ARGUMENT_LINES: usize = 3;

pub struct NoIncludeSource;

pub static RULE: NoIncludeSource = NoIncludeSource;

impl Rule for NoIncludeSource {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.code_files() {
            if !util::is_rust(file.relative()) {
                continue;
            }
            let code = lex::code_only(file.text());
            let with_literals = lex::without_comments(file.text());
            let lines = with_literals.lines().collect::<Vec<_>>();
            for (index, line) in code.lines().enumerate() {
                let Some(found) = INCLUDE.find(line) else {
                    continue;
                };
                let end = (index + ARGUMENT_LINES).min(lines.len());
                if GENERATED.is_match(&lines[index..end].join("\n")) {
                    continue;
                }
                diagnostics.push(Diagnostic::new(
                    ID,
                    file.relative(),
                    index + 1,
                    found.start() + 1,
                    "`include!` でソースを貼り込んでいる",
                    "`include!(\"foo.rs\")` を `mod foo;` にし、責務を表す名前の module として分ける（公開範囲は `pub(super)` などで絞る）。build.rs が生成したコードは `include!(concat!(env!(\"OUT_DIR\"), \"/…\"))` で読む",
                ));
            }
        }
        diagnostics
    }
}
