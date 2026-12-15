//! 意味の無いファイル名・モジュール名（`part1.rs`、`utils.rs` など）の禁止。

use sf_lint_spec::kind::is_mechanical_name;

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule};

pub const ID: &str = "common_no_mechanical_split";

pub struct NoMechanicalSplit;

pub static RULE: NoMechanicalSplit = NoMechanicalSplit;

impl Rule for NoMechanicalSplit {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        context
            .workspace
            .files()
            .iter()
            .filter_map(|file| {
                let name = file.relative().rsplit('/').next()?;
                let stem = name.strip_suffix(".rs")?;
                is_mechanical_name(stem).then(|| {
                    Diagnostic::new(
                        ID,
                        file.relative(),
                        1,
                        1,
                        format!("`{stem}` は責務を表さない名前"),
                        "行数のために割らず、責務ごとに分けてその責務の名前を付ける（例: settings_page / settings_form）",
                    )
                })
            })
            .collect()
    }
}
