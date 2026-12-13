//! 追跡できないメモ・残さない言い回し・コメントアウトされたコードの禁止。
//!
//! コードと散文の区別は形状で判断する。日本語を含む行は散文とみなす。

use std::sync::LazyLock;

use regex::Regex;

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule};

pub const ID: &str = "common_no_prohibited_comment";

/// 生成物を置くディレクトリ。`target` などは読み込みの時点で除いている。
const GENERATED_DIRECTORIES: &[&str] = &["dist", ".ci"];

#[allow(clippy::expect_used, reason = "固定の正規表現はテストで検証する")]
fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("固定の正規表現")
}

static CJK: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"[\u{3040}-\u{30ff}\u{3400}-\u{4dbf}\u{4e00}-\u{9fff}\u{f900}-\u{faff}]")
});
static BARE_TAG: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\b(?:TODO|FIXME|HACK|XXX)\b"));
static ISSUE_REF: LazyLock<Regex> = LazyLock::new(|| pattern(r"#\d"));
// 時間経過の散文とぶつかる語は入れない。
static DEFERRAL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?i)一旦|いったん|とりあえず|取り敢えず|取りあえず|取り急ぎ",
        r"|仮対応|仮実装|仮置き|仮決め|後回し|先送り|なぜか|何故か",
        r"|あとで(?:対応|修正|削除|直す|治す|検討|実装|やる)",
        r"|将来(?:的には|は|の)?(?:対応|削除|変更|修正|改善|実装|検討|予定)",
        r"|workaround",
    ))
});
// 安全根拠とツール制御指示の行は対象外。
static ALLOWED_LINE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"SAFETY|Safety|rustfmt|eslint-disable|prettier-ignore|cspell|spell-checker",
        r"|noqa|type:\s*ignore|deno-lint-ignore|biome-ignore|NOSONAR|fmt::skip",
        r"|istanbul|sonar|pragma|go:generate",
    ))
});
static PROSE_LEAD: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"^(?:e\.g\.|i\.e\.|例[:：]?|注[:：]?|注意[:：]?|NOTE\b|Note\b|[Ss]ee\b|cf\.)")
});
// 散文では始まらない宣言・束縛の形状。
static CODE_DECLARATION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"^(?:fn|struct|enum|trait|type|mod|impl|const|static)\s+\w",
        r"|^let\s+(?:mut\s+)?\w+\s*[:=]",
        r"|^pub(?:\([^)]*\))?\s+(?:fn|struct|enum|mod|const|static|trait|type|use)\b",
        r"|^use\s+[\w:{*]+\s*(?:::|;|$)",
        r"|^return(?:\s*;|\s+\S.*;|\s*$)",
        r"|^import\s+\S+(?:\s+from\b|;|::|$)",
        r"|^from\s+\S+\s+import\b",
        r"|^export\s+(?:default|const|let|function|class|async|\{)",
        r"|^class\s+\w+\s*[\{:(]",
        r"|^async\s+def\s+\w+\s*\(|^def\s+\w+\s*\(",
        r"|^(?:async\s+)?function(?:\s+\w+)?\s*\(",
        r"|^async\s+(?:fn|move|function|def)\b",
        r"|^await\s+\S*[.(;]",
        r"|^self\.",
        r"|^@\w+",
        r"|^#\[",
    ))
});
// 閉じ記号を伴うときだけコードとみなす制御構文の形状。
static CODE_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"^(?:if|for|while)\b.*[\{;:]\s*$",
        r"|^match\s+\S",
        r"|^loop\s*\{",
        r"|^else\s*[\{:]\s*$|^elif\s+|^except\b.*:\s*$|^finally\s*[\{:]\s*$|^try\s*[\{:]\s*$",
        r"|^with\s+\S+\s*:",
    ))
});
static CODE_TAIL: LazyLock<Regex> = LazyLock::new(|| pattern(r"[()=]|::|->"));
static BRACE_ONLY: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[\{\}][;,]?\s*$"));
static CLOSING_ELSE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\}\s*else\b"));

pub struct NoProhibitedComment;

pub static RULE: NoProhibitedComment = NoProhibitedComment;

impl Rule for NoProhibitedComment {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.code_files() {
            let path = file.relative();
            if path
                .split('/')
                .any(|part| GENERATED_DIRECTORIES.contains(&part))
            {
                continue;
            }
            let python = path.ends_with(".py");
            for (index, line) in file.text().lines().enumerate() {
                let Some((body, column)) = comment(line, python) else {
                    continue;
                };
                if ALLOWED_LINE.is_match(line) {
                    continue;
                }
                let full_line = is_full_line_comment(line, python);
                let Some((kind, hint)) = violation(body, full_line) else {
                    continue;
                };
                diagnostics.push(Diagnostic::new(
                    ID,
                    path,
                    index + 1,
                    column,
                    format!("{kind}: {}", excerpt(body)),
                    hint,
                ));
            }
        }
        diagnostics
    }
}

/// 行コメントの本文と開始桁（1 始まり）。
fn comment(line: &str, python: bool) -> Option<(&str, usize)> {
    let column = |index: usize| line[..index].chars().count() + 1;
    if python {
        let index = line.find('#')?;
        let body = line[index + 1..].trim();
        let directive = body.starts_with('!') || body.starts_with('/');
        return (!directive).then(|| (body, column(index)));
    }
    // `http://` のような `:` に続く `//` はコメントではない。
    let index = line
        .match_indices("//")
        .map(|(index, _)| index)
        .find(|&index| !line[..index].ends_with(':'))?;
    Some((line[index + 2..].trim(), column(index)))
}

fn is_full_line_comment(line: &str, python: bool) -> bool {
    let line = line.trim();
    if python {
        line.starts_with('#') && !line.starts_with("#!") && !line.starts_with("#/")
    } else {
        line.starts_with("//")
    }
}

/// 違反なら `(種別, 直し方)`。末尾コメントの散文はコード形状と区別しにくいため、
/// コメントアウトの判定は全行コメントだけに行う。
fn violation(body: &str, full_line: bool) -> Option<(String, &'static str)> {
    if let Some(tag) = BARE_TAG.find(body)
        && !ISSUE_REF.is_match(body)
    {
        return Some((
            format!("追跡不能なメモ({})", tag.as_str()),
            "Issue 番号を添えるか、コメントを消す（例: TODO #123）",
        ));
    }
    if let Some(word) = DEFERRAL.find(body) {
        return Some((
            format!("残さない言い回し({})", word.as_str()),
            "言い換えずに消し、残す判断は Issue 番号付きで書く",
        ));
    }
    (full_line && is_commented_code(body)).then(|| {
        (
            "コメントアウトされたコード".to_string(),
            "履歴は git にあるため、復活させずに消す",
        )
    })
}

fn is_commented_code(body: &str) -> bool {
    if body.is_empty() || CJK.is_match(body) || PROSE_LEAD.is_match(body) {
        return false;
    }
    if CODE_DECLARATION.is_match(body) || CODE_BLOCK.is_match(body) {
        return true;
    }
    if body.contains("=>") && body.is_ascii() && body.contains(['{', ';', ',', '(', ')', '}']) {
        return true;
    }
    if BRACE_ONLY.is_match(body) || CLOSING_ELSE.is_match(body) {
        return true;
    }
    body.ends_with(';')
        && body.is_ascii()
        && CODE_TAIL.is_match(body)
        && !body.starts_with(['-', '=', '>', '<', '*', '/'])
}

fn excerpt(body: &str) -> String {
    if body.chars().count() <= 60 {
        return body.to_string();
    }
    body.chars().take(57).chain("...".chars()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // この file 自身が検査されても違反にならないように、記号は実行時に組み立てる。
    const RS: &str = concat!("/", "/");

    #[test]
    fn comment_body_is_extracted() {
        let line = format!("let u = \"http:{RS}x\"; {RS} note");
        assert_eq!(comment(&line, false).map(|found| found.0), Some("note"));
        assert_eq!(
            comment("x = 1 # note", true).map(|found| found.0),
            Some("note")
        );
        assert_eq!(comment("#!/usr/bin/env python", true), None);
        assert_eq!(comment("let x = 1;", false), None);
    }

    #[test]
    fn tags_need_an_issue_reference() {
        for body in ["TODO: 直す", "fixme later", "HACK: 回避", "XXX 要確認"] {
            assert!(violation(body, true).is_some(), "{body}");
        }
        assert!(violation("TODO #123: 直す", true).is_none());
        assert!(violation("TODO(#123) 直す", true).is_none());
        assert!(violation("呼び出し側は aligned を保証する", true).is_none());
    }

    #[test]
    fn deferral_words_are_violations() {
        for body in [
            "一旦このままにする",
            "とりあえず動く",
            "仮対応の分岐",
            "後回しにする",
            "先送りする",
            "なぜか落ちる",
            "あとで対応する",
            "将来対応する",
            "workaround for crash",
        ] {
            assert!(violation(body, false).is_some(), "{body}");
        }
        for body in [
            "保持している複製を合わせた後で送る",
            "複数あるうちの一つを選ぶ",
            "state が無い場合の代替 ID",
        ] {
            assert!(violation(body, true).is_none(), "{body}");
        }
    }

    #[test]
    fn commented_code_is_detected() {
        for body in [
            "let x: u8 = 1;",
            "fn old() {}",
            "struct Old { v: u8 }",
            "pub fn old() {}",
            "use foo::bar;",
            "return foo;",
            "import os",
            "from x import y",
            "function foo() {",
            "async function foo() {",
            "def foo():",
            "match x {",
            "if let Some(v) = x {",
            "for i in 0..n {",
            "#[derive(Debug)]",
            "} else {",
            "};",
            "Ok(v) => v,",
            "foo();",
            "budget -= 1;",
        ] {
            assert!(is_commented_code(body), "{body}");
        }
    }

    #[test]
    fn prose_mentioning_code_is_clean() {
        for body in [
            "pub(crate) は公開ではない",
            "struct X は値を表す",
            "e.g. foo(x);",
            "例: foo(x) を呼ぶ",
            "幅を更新;",
            "with `X`. Attachment errors",
            "http://example.com/abc",
            "",
            "値を返す",
        ] {
            assert!(!is_commented_code(body), "{body}");
        }
    }
}
