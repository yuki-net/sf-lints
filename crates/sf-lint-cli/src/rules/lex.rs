//! 構文解析をせずにコメントと文字列リテラルを区別する。
//!
//! テキストで判定するルールが、コメントや文言に含まれる識別子を違反にしないために使う。

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Code,
    Comment,
    Literal,
}

/// Rust のコメントを消したテキスト。文字列リテラルと改行は残す。
pub fn without_comments(text: &str) -> String {
    filtered(text, |kind| kind != Kind::Comment)
}

/// Rust のコメントと文字列・文字リテラルを消したテキスト。改行は残す。
pub fn code_only(text: &str) -> String {
    filtered(text, |kind| kind == Kind::Code)
}

fn filtered(text: &str, keep: impl Fn(Kind) -> bool) -> String {
    let characters = text.chars().collect::<Vec<_>>();
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < characters.len() {
        let (kind, end) = token(&characters, index);
        let kept = keep(kind);
        output.extend(
            characters[index..end]
                .iter()
                .filter(|character| kept || **character == '\n'),
        );
        if !kept {
            // 消した範囲の前後の識別子がつながらないようにする。
            output.push(' ');
        }
        index = end;
    }
    output
}

/// `start` から始まる token の種類と終端（含まない）。
fn token(text: &[char], start: usize) -> (Kind, usize) {
    let next = |offset: usize| text.get(start + offset).copied();
    match text[start] {
        '/' if next(1) == Some('/') => (Kind::Comment, line_end(text, start)),
        '/' if next(1) == Some('*') => (Kind::Comment, block_end(text, start)),
        '"' => (Kind::Literal, string_end(text, start)),
        'r' if !continues_identifier(text, start) => match raw_string_end(text, start) {
            Some(end) => (Kind::Literal, end),
            None => (Kind::Code, start + 1),
        },
        '\'' => match char_end(text, start) {
            Some(end) => (Kind::Literal, end),
            None => (Kind::Code, start + 1),
        },
        _ => (Kind::Code, start + 1),
    }
}

fn continues_identifier(text: &[char], start: usize) -> bool {
    let before = |offset: usize| start.checked_sub(offset).map(|index| text[index]);
    match before(1) {
        // `br"..."`・`cr"..."` は raw 文字列の接頭辞。
        Some('b' | 'c') => before(2).is_some_and(is_identifier),
        Some(character) => is_identifier(character),
        None => false,
    }
}

fn is_identifier(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn line_end(text: &[char], start: usize) -> usize {
    text[start..]
        .iter()
        .position(|character| *character == '\n')
        .map_or(text.len(), |offset| start + offset)
}

fn block_end(text: &[char], start: usize) -> usize {
    let mut depth = 0;
    let mut index = start;
    while index < text.len() {
        match (text[index], text.get(index + 1)) {
            ('/', Some('*')) => {
                depth += 1;
                index += 2;
            }
            ('*', Some('/')) => {
                depth -= 1;
                index += 2;
                if depth == 0 {
                    return index;
                }
            }
            _ => index += 1,
        }
    }
    text.len()
}

fn string_end(text: &[char], start: usize) -> usize {
    let mut index = start + 1;
    while index < text.len() {
        match text[index] {
            '\\' => index += 2,
            '"' => return index + 1,
            _ => index += 1,
        }
    }
    text.len()
}

fn raw_string_end(text: &[char], start: usize) -> Option<usize> {
    let hashes = text[start + 1..]
        .iter()
        .take_while(|character| **character == '#')
        .count();
    let open = start + 1 + hashes;
    if text.get(open) != Some(&'"') {
        return None;
    }
    let end = (open + 1..text.len()).find(|&index| {
        text[index] == '"'
            && text[index + 1..]
                .iter()
                .take(hashes)
                .filter(|character| **character == '#')
                .count()
                == hashes
    });
    Some(end.map_or(text.len(), |index| index + 1 + hashes))
}

/// 文字リテラルの終端。lifetime（`'a`）なら `None`。
fn char_end(text: &[char], start: usize) -> Option<usize> {
    match text.get(start + 1)? {
        '\\' => (start + 3..text.len())
            .find(|&index| text[index] == '\'')
            .map(|index| index + 1),
        _ if text.get(start + 2) == Some(&'\'') => Some(start + 3),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_are_removed_but_literals_stay() {
        let text = "let u = \"http://x\"; // note\n/* a /* b */ c */let v = '\"';\n";
        let code = without_comments(text);
        assert!(code.contains("\"http://x\""));
        assert!(!code.contains("note"));
        assert!(code.contains("let v = '\"';"));
    }

    #[test]
    fn literals_are_removed_from_code() {
        let text = "fn f<'a>(x: &'a str) { g(r#\"Old \"q\" \"#, \"Old\", b\"Old\", 'O') }";
        let code = code_only(text);
        assert!(!code.contains("Old"));
        assert!(!code.contains('O'));
        assert!(code.contains("<'a>"));
    }
}
