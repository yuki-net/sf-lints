# boundary_layer_dependency

## What it does

workspace の member crate の依存（通常・開発・ビルド・target 別）が、種別の許可表に沿うかを検査する。種別は各 crate の `[package.metadata.snowfairy] kind` が宣言し、許可表は `sf-lint-spec` の `Kind::allowed_dependencies` が持つ。種別が未宣言・不正な crate は `common_crate_kind` が報告し、ここでは読み飛ばす。あわせて次も検査する。

- Client 共通層（`app-shell` / `app-core` / `app-kit` / `client`）の `windows` / `raw-window-handle` 依存
- 画面を持たない層（contract / `client` / `feature` / host 側 / `app-core` / `extension-worker`）の `gpui` / `gpui-pre` / `rfd` 依存
- `feature` から `app-kit` / `app-shell` への依存（許可表で禁止。help は画面の Entity を `app-workbench`、部品を `app-kit` へ移すよう案内する）
- Host 側の crate から機能 crate（`feature`）への依存のうち `default-features = false` を書いていないもの
- 機能 crate から `host-infra` への依存のうち `optional = true` を書いていないもの
- `app-launcher` から契約 crate への依存で、`app_identity` 以外の module を参照するもの

## Why

依存が逆向きになると、下の層が上の層の都合で壊れ、拡張や Host を単独でビルドできなくなる。Host 側の crate が機能 crate を既定 feature のまま引くと、client 側の実装が Host のバイナリへ入る。逆に機能 crate が Host の実装を既定 feature のまま引くと、client と wasm のビルドへ Host の実装が入る。どちらも許可表だけでは表せないので、依存の書き方まで検査する。

## Bad

```toml
# crates/sf-protocol/Cargo.toml（contract）
[dependencies]
sf-host-runtime = { path = "../sf-host-runtime" }
```

```toml
# crates/sf-host/Cargo.toml（host-composition）
[dependencies]
sf-terminal = { path = "../sf-terminal" }
```

## How to fix

- 依存を逆向きにせず、共有する契約を下の層（contract）へ移して参照させる。出力の help に、その種別が依存できる種別を列挙する。
- 種別を書き換えて通さない。違反は、1 つの crate に責務が 2 つ同居した印であることが多い。束ねる部分（worker や機能 crate をまとめて動かす処理）は組み立て側（`host-composition` など）へ置く。
- 新しい crate に分けるのは、その部分に別の利用者がいるか、依存してよい範囲が違うときだけにする。
- Host 側の crate から機能 crate を参照するときは `default-features = false, features = ["host"]` で依存する。
- 機能 crate が Host 側の実装を参照するときは `optional = true` にして、`host` feature だけで有効にする。
- 例外ファイルは持たない。依存方向そのものを直す。
