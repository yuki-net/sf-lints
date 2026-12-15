//! 解析中の crate がルールの対象かを判定する。

use std::{env, fs};

use rustc_lint::LateContext;
use sf_lint_spec::kind::{Kind, declared_kind_name};

/// 画面を描画し得る crate か。種別が未宣言の crate は、見落とさないように対象にする。
pub fn renders(_cx: &LateContext<'_>) -> bool {
    declared_kind().is_none_or(Kind::renders)
}

/// 解析中の package の `Cargo.toml` が宣言する種別。
fn declared_kind() -> Option<Kind> {
    let directory = env::var("CARGO_MANIFEST_DIR").ok()?;
    let manifest = fs::read_to_string(format!("{directory}/Cargo.toml")).ok()?;
    Kind::parse(declared_kind_name(&manifest)?)
}
