# state_no_untyped_json

## What it does

`state` モジュール（`state/` の中と `state.rs`）で、型の無い JSON（`serde_json::Value`・`serde_json::Map`）を使う書き方を検査する。
`serde_json::from_str` などで型付きの値へ変換するのは対象外。

## Why

`serde_json::Value` は中身の形を型で表さない。state が `Value` を持ち回ると、どのキーがあるか・型が何かを
読む側が毎回確かめることになり、形が変わっても型検査で気付けない。外から来た JSON は受け取った場所
（adapter や契約 crate の wire）で型に直し、state には変換後の型だけを渡す。

## Bad

```rust
// crates/sf-app-core/src/state/panels.rs
fn panel_state(&self) -> Result<serde_json::Value, String> { /* ... */ }
```

## How to fix

- JSON を受け取る adapter（または契約 crate の wire）で、型付きの struct / enum へ変換する。
- state のメソッドは変換後の型を受け取り・返す。
- 形が決まらない値（拡張機能が定義する設定など）を扱うなら、契約 crate に用途の名前の型を置き、`Value` はその中に閉じ込める。
