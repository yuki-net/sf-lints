# common_no_external_path_module

## What it does

`#[path = "..."]` の値に `..` を含み、crate の外のソースを読み込む参照を検査する。
同じ crate 内の module 振り分け（`..` を含まない path）は対象外。

## Why

他 crate のソースを `#[path]` で読むと、crate 境界を飛び越えて型と依存を共有してしまい、
依存方向の検査が効かなくなる。

## Bad

```rust
// crates/sf-app/src/ui/lib.rs
#[path = "../../../tools/devtools/mod.rs"]
mod devtools;
```

## How to fix

- 他 crate のソースは crate として接続し、公開 API を経由する。
- 1 つの crate だけが使うコードなら、その crate の中へ移す。
