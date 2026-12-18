# common_no_include_source

## What it does

`include!` で Rust のソースを貼り込む書き方を検査する。build.rs が `OUT_DIR` に生成したコードを
`include!(concat!(env!("OUT_DIR"), "/…"))` で読むものは対象外。`include_str!`・`include_bytes!` も対象外。

## Why

`include!` で貼り込んだファイルは、読み込む側と同じ module の一部になる。ファイルは分かれても
責務・公開範囲・依存は分かれないため、行数の上限（`common_max_file_lines`）を形だけ守る分割になる。
`mod` にすれば、責務ごとに名前と公開範囲が付き、他のルール（module の向き・純度）も効く。

## Bad

```rust
// crates/sf-app-workbench/src/view/features/settings/fields.rs
include!("field_rows.rs");
include!("effective_values.rs");
```

## How to fix

- `include!("foo.rs")` を `mod foo;` にし、`foo` を責務を表す名前にする。
  読み込む側の private な項目を使っていたら、`pub(super)` などで必要な分だけ公開する。
- 貼り込んだ先で `impl` を足していたなら、その型の module に `impl` ごと移す。
- 行数が理由なら、行ではなく責務（型・機能・view の部品）で分ける。
- build.rs の生成物は `include!(concat!(env!("OUT_DIR"), "/…"))` で読む。生成物を手書きのソースとしてリポジトリに置かない。
