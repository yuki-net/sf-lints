# sf-lints

SnowFairy 本体（`yuki-net/snowfairy`）専用の lint 集。本体からは公開 Git URL（タグ固定）で参照する。

## 構成

```
Cargo.toml                    # stable の workspace
crates/
  sf-lint-spec/               # Snowfairy の crate の役割定義（UI / State / Feature / Protocol など）
  sf-dylint/                  # dylint ルール。独立 workspace（nightly）
    rust-toolchain.toml       # nightly の指定はこのディレクトリに閉じ込める
    src/<rule>.rs             # 1 ルール 1 ファイル。file 名（snake_case）と lint 名を揃える
    src/lib.rs                # mod と register_lints への登録
    src/scope.rs              # 対象 crate の判定（sf-lint-spec を参照）
    fixtures/<rule>/fail/     # 違反の入力
    fixtures/<rule>/pass/     # 準拠の入力
    tests/ui.rs               # fixtures を dylint の UI テストとして走らせる
    tests/catalog.rs          # 実装・登録・理由カタログの 1 対 1 整合
    docs/rules/<rule>.md      # 理由カタログ（What it does / Why / Bad / How to fix）
```

ルートの `Cargo.toml` は `crates/sf-dylint` を `exclude` する。ルートで実行する `cargo` は stable、`crates/sf-dylint` で実行する `cargo` は nightly になる。

## 対象 crate の判定

どの crate がどの役割かは `crates/sf-lint-spec/src/lib.rs` だけが持つ。ルールは役割を問い合わせ、対象外の crate を読み飛ばす。Snowfairy に crate を足したら、ここに役割を登録する。

## ルール

### sf-dylint（rustc の解決結果が要る検査）

| ルール | 内容 |
| --- | --- |
| [`ui_thread_blocking_io`](crates/sf-dylint/docs/rules/ui_thread_blocking_io.md) | 描画中のブロッキング I/O |
| [`stale_async_write`](crates/sf-dylint/docs/rules/stale_async_write.md) | await 後に世代を確認せず状態を上書きする |
| [`ui_no_notify_in_render`](crates/sf-dylint/docs/rules/ui_no_notify_in_render.md) | 描画中の `notify` |
| [`boundary_no_raw_rpc_in_view`](crates/sf-dylint/docs/rules/boundary_no_raw_rpc_in_view.md) | view からの wire/RPC の直接利用 |

## テスト用フィクスチャ

`crates/sf-dylint/fixtures/<rule>/`（`<rule>` は kebab-case）に、入力の `.rs` と期待する診断の `.stderr` を同名で対に置く。

- `fail/`: ルールが違反を報告する入力。`.stderr` は出るべき診断そのもの
- `pass/`: ルールが何も報告しない入力。`.stderr` は空

`.stderr` はバイト列で比較するため、`.gitattributes` で改行を LF に固定している。

足す手順:

1. `fail/<名前>.rs` と `pass/<名前>.rs` を書く。外部 crate は使わず、必要な型はファイル内に定義する
2. 同名の `.stderr` を置く。`cargo test --locked` の失敗出力が保存先を示すので、内容を確かめて置き換える
3. 新しいルールなら `tests/ui.rs` にテスト関数を足す

## 開発

```sh
# stable（ルート）
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

# nightly（rust-toolchain.toml が指定する。rustup show で揃う）
cd crates/sf-dylint
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

## ルールを足す

1. `crates/sf-dylint/src/<rule>.rs` に `declare_lint!` と lint pass を書く
2. `src/lib.rs` に `mod` と `register_lints` の登録を足す
3. `fixtures/<rule>/fail` と `pass` に `.rs` と `.stderr` を対で置き、`tests/ui.rs` にテストを足す
4. `docs/rules/<rule>.md` を 4 見出し（`## What it does` / `## Why` / `## Bad` / `## How to fix`）で書く
5. 本体側の `tools/ci/routes/dylint.py` の `RULES` に足し、新しいタグを切ってそれを本体から参照する

## 本体からの利用と版の管理

```sh
cargo dylint --git https://github.com/yuki-net/sf-lints --tag <タグ> --pattern crates/sf-dylint --all --workspace
```

- `dylint_linting` の版は、本体側の `cargo-dylint` / `dylint-link` の版と揃える（本体の `tools/ci/routes/dylint.py` の `VERSION` と一致させる）。
- 本体からはタグで固定する。タグを上げるときは本体側の PR で参照先を更新する。
- `v0.1.0` は再編前の構成（ルートが dylint ライブラリ）を指す。
