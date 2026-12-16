# common_no_duplicate_type_name

## What it does

同じ名前の公開型（`pub struct` / `pub enum` / `pub trait`）が複数の crate にあるかを検査する。
crate は package 名で区別する。contract・feature・app-shell・app-workbench 種別の crate
（`Kind::scopes_type_names_by_module`）は、crate 内の module 単位で区別する。

## Why

同名の公開型が複数あると参照が曖昧になり、読み手が取り違える。

## Bad

```rust
// crates/sf-protocol/src/terminal.rs
pub struct Shared;

// crates/sf-protocol/src/document.rs
pub struct Shared;
```

## How to fix

- どちらかの型を、役割が分かる別の名前にする（`Shared` のような総称を避ける）。
- 同じ意味の型なら、定義を 1 つにして参照させる。
