# ui_desktop_layout_contract

## What it does

Desktop の Layout 契約を、`crates` / `tools` の Rust コードから検査する。

- 廃止した Layout / Zone の識別子・メソッド署名・保存名
- `PanelHost` への Zone 所属の二重保持
- Feature の画面（`src/view/features/` 配下。`sf-app-workbench` が持つ）からの Layout 内部表現・
  viewport・user-agent・file dialog・スクロールの直接利用

コメントは対象外。識別子の検査は文字列リテラルも除く。

## Why

Panel や Feature ごとの独自の Layout 管理が増えると、配置の状態が二重になり、保存と復元が壊れる。

## Bad

```rust
// crates/sf-app-workbench/src/view/features/editor/render.rs
fn render(window: &Window) {
    window.viewport_size();
    div().overflow_y_scroll();
}
```

## How to fix

- 旧 API は共通 Layout API（`crates/sf-app-shell/src/model/layout/`）へ寄せる。
- Feature の共通操作は client 側の wrapper（`scroll_viewport`・DocumentClient など）を使う。
