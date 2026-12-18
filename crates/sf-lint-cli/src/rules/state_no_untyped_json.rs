//! `state` に型の無い JSON（`serde_json::Value`）を持ち込む書き方の禁止。

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, util};

pub const ID: &str = "state_no_untyped_json";

const UNTYPED: &[&str] = &["Value", "Map"];

pub struct NoUntypedJson;

pub static RULE: NoUntypedJson = NoUntypedJson;

impl Rule for NoUntypedJson {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.files() {
            let path = file.relative();
            if !util::under(path, "crates")
                || !util::is_rust(path)
                || !util::in_module(path, "state")
            {
                continue;
            }
            let Some(syntax) = context.syntax(file) else {
                continue;
            };
            let mut matcher = util::Matcher::new(|parts: &[(String, proc_macro2::Span)]| {
                parts[0].0 == "serde_json"
                    && parts
                        .get(1)
                        .is_some_and(|(name, _)| UNTYPED.contains(&name.as_str()))
            });
            matcher.scan(syntax);
            diagnostics.extend(util::unique_lines(matcher.hits).into_iter().map(
                |(used, line, column)| {
                    Diagnostic::new(
                        ID,
                        path,
                        line,
                        column,
                        format!("`state` が型の無い JSON（`{used}`）を扱っている"),
                        "JSON は受け取った adapter（または契約 crate の wire）で型付きの struct / enum に変換し、state には変換後の型だけを渡す。形が決まらない値なら、契約 crate に用途の名前の型を置く",
                    )
                },
            ));
        }
        diagnostics
    }
}
