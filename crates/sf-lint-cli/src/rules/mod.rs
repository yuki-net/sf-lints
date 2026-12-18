//! ルールの登録と実行。
//!
//! 1 ルール 1 ファイル。file 名・`ID`・`docs/rules/<ID>.md` の 3 つを揃える。
//! 揃っているかは `tests/catalog.rs` が検査する。

mod boundary_layer_dependency;
mod boundary_module_direction;
mod boundary_module_purity;
mod common_crate_kind;
mod common_max_file_lines;
mod common_no_deep_super;
mod common_no_duplicate_type_name;
mod common_no_external_path_module;
mod common_no_include_source;
mod common_no_mechanical_split;
mod common_no_orphan_file_dir;
mod common_no_prohibited_comment;
mod feature_no_cross_use;
mod lex;
mod protocol_no_language_data;
mod state_no_untyped_json;
mod ui_desktop_layout_contract;
mod util;
mod web_no_explicit_any;

use std::cell::RefCell;

use crate::{Diagnostic, SourceFile, SourceTree};

pub use common_max_file_lines::LIMIT as MAX_FILE_LINES;

/// ルールに渡す検査対象。
pub struct CheckContext<'a> {
    pub workspace: &'a SourceTree,
    errors: RefCell<Vec<String>>,
}

impl<'a> CheckContext<'a> {
    pub fn new(workspace: &'a SourceTree) -> Self {
        Self {
            workspace,
            errors: RefCell::new(Vec::new()),
        }
    }

    /// 構文木。解析できない file は握り潰さず、実行全体を失敗させる。
    pub fn syntax<'b>(&self, file: &'b SourceFile) -> Option<&'b syn::File> {
        match file.syntax() {
            Ok(syntax) => Some(syntax),
            Err(error) => {
                self.errors
                    .borrow_mut()
                    .push(format!("{}: 構文解析できない: {error}", file.relative()));
                None
            }
        }
    }

    fn take_errors(&self) -> Vec<String> {
        self.errors.borrow_mut().drain(..).collect()
    }
}

pub trait Rule: Sync {
    fn id(&self) -> &'static str;
    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic>;
}

static RULES: &[&dyn Rule] = &[
    &boundary_layer_dependency::RULE,
    &boundary_module_direction::RULE,
    &boundary_module_purity::RULE,
    &common_crate_kind::RULE,
    &common_max_file_lines::RULE,
    &common_no_deep_super::RULE,
    &common_no_duplicate_type_name::RULE,
    &common_no_external_path_module::RULE,
    &common_no_include_source::RULE,
    &common_no_mechanical_split::RULE,
    &common_no_orphan_file_dir::RULE,
    &common_no_prohibited_comment::RULE,
    &feature_no_cross_use::RULE,
    &protocol_no_language_data::RULE,
    &state_no_untyped_json::RULE,
    &ui_desktop_layout_contract::RULE,
    &web_no_explicit_any::RULE,
];

pub fn rules() -> &'static [&'static dyn Rule] {
    RULES
}

pub fn rule_ids() -> &'static [&'static str] {
    &[
        boundary_layer_dependency::ID,
        boundary_module_direction::ID,
        boundary_module_purity::ID,
        common_crate_kind::ID,
        common_max_file_lines::ID,
        common_no_deep_super::ID,
        common_no_duplicate_type_name::ID,
        common_no_external_path_module::ID,
        common_no_include_source::ID,
        common_no_mechanical_split::ID,
        common_no_orphan_file_dir::ID,
        common_no_prohibited_comment::ID,
        feature_no_cross_use::ID,
        protocol_no_language_data::ID,
        state_no_untyped_json::ID,
        ui_desktop_layout_contract::ID,
        web_no_explicit_any::ID,
    ]
}

/// 全ルールを 1 度ずつ走らせて返す。
pub fn run(workspace: &SourceTree) -> Result<Vec<Diagnostic>, String> {
    let context = CheckContext::new(workspace);
    let mut diagnostics = Vec::new();
    for rule in rules() {
        diagnostics.extend(rule.check(&context));
    }
    let errors = context.take_errors();
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    // 出力順を固定する（CI のログと差分を安定させる）。
    diagnostics.sort_by(|left, right| {
        (left.path.as_str(), left.line, left.rule).cmp(&(
            right.path.as_str(),
            right.line,
            right.rule,
        ))
    });
    Ok(diagnostics)
}
