# ui_desktop_layout_contract

## What it does

Desktop の Layout 契約を、`apps` / `crates` / `tools` / `external-extensions` の Rust コードから検査する。

- 廃止した Layout / Zone の識別子・メソッド署名・保存名
- `PanelHost` への Zone 所属の二重保持
- Feature（機能 crate の view、`external-extensions/*-ui`）からの Layout 内部表現・viewport・
  user-agent・file dialog・スクロールの直接利用
- `sf-workspace` の Layout 内部 module の公開

コメントは対象外。識別子の検査は文字列リテラルも除く。

## Why

Panel や Feature ごとの独自の Layout 管理が増えると、配置の状態が二重になり、保存と復元が壊れる。

## Bad

```rust
// crates/sf-editor/src/view/mod.rs
fn render(window: &Window) {
    window.viewport_size();
    div().overflow_y_scroll();
}
```

## How to fix

- 旧 API は共通 Layout API（`crates/sf-workspace/src/layout.rs`）へ寄せる。
- Feature の共通操作は client 側の wrapper（`scroll_viewport`・DocumentClient など）を使う。
