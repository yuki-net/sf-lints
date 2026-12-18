# boundary_module_purity

## What it does

`crates/` 配下の標準モジュール（`model` / `port` / `service` / `adapter` / `state` / `view`）が、
触ってはいけないものを使っていないかを検査する。禁止事項は `sf-lint-spec` の
`module_purity` の表が持つ。

| モジュール | GPUI | 直接 I/O |
| --- | --- | --- |
| `model` / `port` / `service` / `state` | 禁止 | `fs` / `net` / `process` を禁止（`std::net` のアドレス値の型は可） |
| `adapter` | 禁止 | 可 |
| `view` | 可 | `fs` / `net` / `process` / `io` を禁止 |

直接 I/O は `std::` と `tokio::` の該当モジュール、およびその glob import。
`std::io::Error` などの型や trait は、`view` 以外では使える。
標準モジュールはディレクトリ（`state/`）とファイル（`state.rs`）のどちらも対象にする。
入れ子のときは path のいちばん内側の名前で判定する（`adapter/connection/state.rs` は `state`）。
`app-kit` 種別の crate は全体を `view` として扱う。

描画しない種別（`feature`・`app-core`・Host 側・`contract` など。`Kind::renders` が偽のもの）は、
`view` や `lib.rs` を含む crate 内のすべての `.rs` で GPUI を禁止する。help には種別ごとの移し先
（`Kind::gpui_destination`）を出す。GPUI を使ってよいのは
`app-kit`・`app-shell`・`app-workbench`・`app-launcher`・`app-entry` だけ。

## Why

- 値・規則・状態遷移が GPUI や I/O に依存すると、単体テストができず、Host 側の crate へ
  持ち込めなくなる。
- 描画処理は UI スレッドで走る。`view` で同期 I/O を呼ぶとフレームが止まり、入力も描画も固まる。
  `view` が I/O を持つと、同じデータを `state` と `view` の 2 箇所で読むことにもなる。

## Bad

```rust
// crates/sf-editor/src/view/mod.rs（feature は描画しない）
use gpui::{Context, Render};
```

```rust
// crates/sf-files/src/view/list.rs
use std::fs;

pub fn entries(path: &str) -> Vec<String> {
    fs::read_dir(path).unwrap().flatten().map(|e| e.path().display().to_string()).collect()
}
```

## How to fix

- I/O は `adapter` に置き、`port`（trait）の実装にする。呼び出し側は `port` 越しに受け取る。
- `view` は渡された値だけを描く。結果は props・イベントで受け取る。
- GPUI を使う処理は `view` へ移し、`state` / `service` は GPUI 型を持たない形にする。
- `tests/state.rs` のように、ファイル名が標準モジュール名と重なっているだけなら、役割で名付け直す
  （テストなら確かめる内容で、例: `state_restore.rs`）。
- 描画しない種別では、help の移し先に従う。
  - `feature`: 画面の Entity を `app-workbench`（`src/view/features/<機能>/`）へ、描画の部品を `app-kit` へ移し、
    model / state / 宣言だけを残す。
  - `app-core`: GPUI との橋渡しを `app-shell` の view へ移す。
  - それ以外: 描画は app 側に任せ、contract の値だけを渡す。
