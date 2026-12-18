# common_no_path_attribute

## What it does

`#[path = "..."]` による module の読み込みを検査する。help は path の形ごとに直し方を出す。

| path の形 | help |
| --- | --- |
| `..` を含む（crate の外） | crate として接続する |
| `mod x;` の既定の場所（`x.rs` / `x/mod.rs`） | `#[path]` を消す |
| それ以外（別名・別の場所） | ファイルを既定の場所へ移すか、module 名を場所に合わせる |

## Why

- `#[path]` があると、module 名とファイルの場所が一致しなくなる。module の木をファイルの木から
  読めず、標準モジュールや層の判定（path で決まる lint）も実際の module とずれる。
- crate の外を読むと、crate 境界を飛び越えて型と依存を共有し、依存方向の検査が効かなくなる。

## Bad

```rust
// crates/sf-app-core/src/state/mod.rs
#[path = "web_host/state.rs"]
mod web_replica;
```

```rust
// crates/sf-host/tests/search.rs
#[path = "search_cancel/mod.rs"]
mod search_cancel;
```

## How to fix

- 既定の場所を指しているだけなら `#[path]` を消す。
- 別名で読んでいるなら、ファイルを `mod` の名前どおりの場所へ移す（`state/web_replica.rs`）か、
  module 名をファイルの場所に合わせる（`mod web_host;`）。
- 他 crate のソースは crate として接続し、公開 API を経由する。
