//! TypeScript で型を `any` と書く書き方の禁止。

use std::sync::LazyLock;

use regex::Regex;

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule};

pub const ID: &str = "web_no_explicit_any";

/// 型の位置に置かれた `any`（`: any`・`as any`・`<any>`・`any[]`・`| any` など）。
#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
static ANY_TYPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:[:<,|&(\[]|=>|\bas|\bextends|\bkeyof)\s*any\b").expect("固定の正規表現")
});

pub struct NoExplicitAny;

pub static RULE: NoExplicitAny = NoExplicitAny;

impl Rule for NoExplicitAny {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.code_files() {
            let path = file.relative();
            // 生成された型宣言（`.d.ts`）は書き手が選べないので対象にしない。
            if !(path.ends_with(".ts") || path.ends_with(".tsx")) || path.ends_with(".d.ts") {
                continue;
            }
            for (index, line) in code_only(file.text()).lines().enumerate() {
                let Some(found) = ANY_TYPE.find(line) else {
                    continue;
                };
                diagnostics.push(Diagnostic::new(
                    ID,
                    path,
                    index + 1,
                    found.end() - 2,
                    "型を `any` にしている",
                    "値の形が分かるなら型（interface / type）を書く。外から来て形が分からない値は `unknown` で受け、型ガード（`typeof`・`in`・検証関数）で絞ってから使う",
                ));
            }
        }
        diagnostics
    }
}

/// TypeScript のコメントと文字列（`'…'`・`"…"`・`` `…` ``）を空白にしたテキスト。改行は残す。
fn code_only(text: &str) -> String {
    let characters = text.chars().collect::<Vec<_>>();
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < characters.len() {
        let current = characters[index];
        let next = characters.get(index + 1).copied();
        let end = match (current, next) {
            ('/', Some('/')) => until(&characters, index, |character, _| character == '\n'),
            ('/', Some('*')) => {
                until(&characters, index + 2, |character, next| {
                    character == '*' && next == Some('/')
                }) + 2
            }
            ('\'' | '"' | '`', _) => string_end(&characters, index, current),
            _ => {
                output.push(current);
                index += 1;
                continue;
            }
        };
        let end = end.min(characters.len());
        output.extend(
            characters[index..end].iter().map(
                |character| {
                    if *character == '\n' { '\n' } else { ' ' }
                },
            ),
        );
        index = end;
    }
    output
}

fn until(characters: &[char], start: usize, stop: impl Fn(char, Option<char>) -> bool) -> usize {
    (start..characters.len())
        .find(|&index| stop(characters[index], characters.get(index + 1).copied()))
        .unwrap_or(characters.len())
}

fn string_end(characters: &[char], start: usize, quote: char) -> usize {
    let mut index = start + 1;
    while index < characters.len() {
        match characters[index] {
            '\\' => index += 2,
            character if character == quote => return index + 1,
            '\n' if quote != '`' => return index,
            _ => index += 1,
        }
    }
    characters.len()
}
