//! 共通型の crate は表示言語データを読み込まない・埋め込まない。

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use sf_lint_spec::kind::Kind;

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, lex, util};

pub const ID: &str = "protocol_no_language_data";

#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("固定の正規表現")
}

// `assets/locales` への path リテラル。ディレクトリごと列挙する指定も拾う。
static LANGUAGE_RESOURCE: LazyLock<Regex> = LazyLock::new(|| pattern(r#""[^"\n]*locales(?:/|")"#));
// 言語パックの埋め込み。引数がリテラルか、埋め込んだローカル定義なら埋め込みとみなす。
static PACK_CALL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"\bLocalePack\s*::\s*from_json\s*\(\s*&?\s*",
        r#"(?:(?P<literal>r?#{0,2}")|(?P<name>[A-Za-z_][A-Za-z0-9_]*))"#,
    ))
});
static INCLUDED_DATA: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"\b(?:const|static|let)\s+(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)[^=;\n]*=",
        r"\s*include_(?:str|bytes)!",
    ))
});

pub struct NoLanguageData;

pub static RULE: NoLanguageData = NoLanguageData;

impl Rule for NoLanguageData {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.code_files() {
            let path = file.relative();
            if !util::is_rust(path) {
                continue;
            }
            let Some(krate) = context.workspace.crate_of(path) else {
                continue;
            };
            if krate.kind() != Some(Kind::Contract) {
                continue;
            }
            let crate_name = krate.name.as_str();
            let text = lex::without_comments(file.text());
            let report = |message: &str| {
                Diagnostic::new(
                    ID,
                    path,
                    1,
                    1,
                    format!("{crate_name} は{message}"),
                    "文言は app-kit 種別の crate が所有する。共通型は呼び出し側が渡すデータだけを検証する",
                )
            };
            if LANGUAGE_RESOURCE.is_match(&text) {
                diagnostics.push(report("言語リソースを直接読み込めない"));
            }
            if embeds_language_pack(&text) {
                diagnostics.push(report("言語パックのデータを埋め込めない"));
            }
        }
        diagnostics
    }
}

fn embeds_language_pack(text: &str) -> bool {
    let mut embedded = BTreeSet::from(["include_str", "include_bytes"]);
    embedded.extend(
        INCLUDED_DATA
            .captures_iter(text)
            .filter_map(|found| found.get(1))
            .map(|name| name.as_str()),
    );
    PACK_CALL.captures_iter(text).any(|call| {
        call.name("literal").is_some()
            || call
                .name("name")
                .is_some_and(|name| embedded.contains(name.as_str()))
    })
}
