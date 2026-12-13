//! 違反の出力。rustc / cargo の診断と同じ形にして、エディタとCIの注釈が
//! そのまま解釈できるようにする。

/// 1 件の違反。
pub struct Diagnostic {
    pub rule: &'static str,
    /// リポジトリルートからの `/` 区切り path。
    pub path: String,
    /// 1 始まり。rustc の表記に合わせる。
    pub line: usize,
    /// 1 始まり。
    pub column: usize,
    pub message: String,
    /// 直し方の 1 行。カタログ本文より短く、出力だけでも直せる粒度にする。
    pub hint: String,
}

impl Diagnostic {
    pub fn new(
        rule: &'static str,
        path: &str,
        line: usize,
        column: usize,
        message: impl Into<String>,
        hint: impl Into<String>,
    ) -> Self {
        Self {
            rule,
            path: path.to_string(),
            line,
            column,
            message: message.into(),
            hint: hint.into(),
        }
    }

    /// 理由カタログの URL。検査対象のリポジトリには文書が無いので、版に対応する公開 URL を出す。
    pub fn doc_path(rule: &str) -> String {
        format!(
            "https://github.com/yuki-net/sf-lints/blob/v{}/crates/sf-lint-cli/docs/rules/{rule}.md",
            env!("CARGO_PKG_VERSION")
        )
    }

    pub fn render(&self) -> String {
        format!(
            "{}:{}:{}: error[arch::{}]: {}\n  = help: {}\n  = doc: {}",
            self.path,
            self.line,
            self.column,
            self.rule,
            self.message,
            self.hint,
            Self::doc_path(self.rule),
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    Text,
}

impl ReportFormat {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "text" | "human" => Some(Self::Text),
            _ => None,
        }
    }
}
