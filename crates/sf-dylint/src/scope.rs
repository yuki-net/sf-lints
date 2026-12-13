//! 解析中の crate がルールの対象かを判定する。

use rustc_lint::LateContext;
use rustc_span::def_id::LOCAL_CRATE;
use sf_lint_spec::role_of_crate;

/// 画面を描画し得る crate か。役割が未登録の crate は、見落とさないように対象にする。
pub fn renders(cx: &LateContext<'_>) -> bool {
    role_of_crate(cx.tcx.crate_name(LOCAL_CRATE).as_str()).is_none_or(|role| role.can_render())
}
