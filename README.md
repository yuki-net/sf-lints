# sf-lints

SnowFairy 本体（`yuki-net/snowfairy`）専用の lint 集。本体からは公開 Git URL（タグ固定）で参照する。

## 構成

```
Cargo.toml                    # stable の workspace
crates/
  sf-lint-spec/               # crate の種別と標準モジュールの表（crate 名の一覧は持たない）
  sf-lint-cli/                # 型解決が不要な検査の CLI（stable）
    src/rules/<rule_id>.rs    # 1 ルール 1 ファイル。file 名と ID を揃える
    tests/catalog.rs          # 実装と理由カタログの 1 対 1 整合
    tests/*.rs                # ルールごとの違反・準拠ケース
    docs/rules/<rule_id>.md   # 理由カタログ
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

crate の種別は各 crate の `Cargo.toml`（`[package.metadata.snowfairy] kind`）が宣言し、`common_crate_kind` が名前の接頭辞との整合を検査する。種別ごとの依存の許可表と標準モジュールの順位は `crates/sf-lint-spec/src/kind.rs` だけが持つ。crate 名の一覧は持たない。旧い役割表（`Role`）は、移行が済むまで残る既存ルールだけが使う。

## ルール

### sf-lint-cli（構文・manifest・path で判定できる検査）

| ルール | 内容 |
| --- | --- |
| [`common_max_file_lines`](crates/sf-lint-cli/docs/rules/common_max_file_lines.md) | 1 ファイル 350 行の上限 |
| [`common_no_deep_super`](crates/sf-lint-cli/docs/rules/common_no_deep_super.md) | `super` を 2 段以上たどる path |
| [`common_no_duplicate_type_name`](crates/sf-lint-cli/docs/rules/common_no_duplicate_type_name.md) | 複数の crate にある同名の公開型 |
| [`common_no_external_path_module`](crates/sf-lint-cli/docs/rules/common_no_external_path_module.md) | `#[path]` で crate の外を読み込む参照 |
| [`common_no_include_source`](crates/sf-lint-cli/docs/rules/common_no_include_source.md) | `include!` でソースを貼り込む分割（build.rs の生成物は対象外） |
| [`common_crate_kind`](crates/sf-lint-cli/docs/rules/common_crate_kind.md) | crate の種別宣言と標準モジュールの形 |
| [`common_no_mechanical_split`](crates/sf-lint-cli/docs/rules/common_no_mechanical_split.md) | `part1.rs` や `utils.rs` など責務を表さない名前 |
| [`common_no_orphan_file_dir`](crates/sf-lint-cli/docs/rules/common_no_orphan_file_dir.md) | `foo.rs` と `foo/` の併置 |
| [`common_no_prohibited_comment`](crates/sf-lint-cli/docs/rules/common_no_prohibited_comment.md) | 追跡できないメモ・先送りの言い回し・コメントアウト |
| [`feature_no_cross_use`](crates/sf-lint-cli/docs/rules/feature_no_cross_use.md) | 機能 crate 同士の直接参照 |
| [`protocol_no_language_data`](crates/sf-lint-cli/docs/rules/protocol_no_language_data.md) | 共通型の crate の言語データ |
| [`state_no_untyped_json`](crates/sf-lint-cli/docs/rules/state_no_untyped_json.md) | `state` で型の無い JSON（`serde_json::Value`）を扱う書き方 |
| [`ui_desktop_layout_contract`](crates/sf-lint-cli/docs/rules/ui_desktop_layout_contract.md) | 廃止した Layout API と Feature からの内部依存 |
| [`web_no_explicit_any`](crates/sf-lint-cli/docs/rules/web_no_explicit_any.md) | TypeScript で型を `any` と書く書き方 |
| [`boundary_layer_dependency`](crates/sf-lint-cli/docs/rules/boundary_layer_dependency.md) | crate の種別ごとの依存方向 |
| [`boundary_module_direction`](crates/sf-lint-cli/docs/rules/boundary_module_direction.md) | crate 内の標準モジュールの参照方向 |
| [`boundary_module_purity`](crates/sf-lint-cli/docs/rules/boundary_module_purity.md) | 標準モジュールごとの GPUI・直接 I/O の禁止 |

違反は `path:line:column: error[arch::<rule_id>]` で出る。例外リストは持たない。

### sf-dylint（rustc の解決結果が要る検査）

| ルール | 内容 |
| --- | --- |
| [`ui_thread_blocking_io`](crates/sf-dylint/docs/rules/ui_thread_blocking_io.md) | 描画中のブロッキング I/O |
| [`stale_async_write`](crates/sf-dylint/docs/rules/stale_async_write.md) | await 後に世代を確認せず状態を上書きする |
| [`ui_no_notify_in_render`](crates/sf-dylint/docs/rules/ui_no_notify_in_render.md) | 描画中の `notify` |
| [`boundary_no_raw_rpc_in_view`](crates/sf-dylint/docs/rules/boundary_no_raw_rpc_in_view.md) | view からの wire/RPC の直接利用 |

## テスト用フィクスチャ

sf-lint-cli は `tests/*.rs` が一時ディレクトリに入力を組み立てる。ルールには違反ケースと準拠ケースを必ず対で足す。

sf-dylint は `crates/sf-dylint/fixtures/<rule>/`（`<rule>` は kebab-case）に、入力の `.rs` と期待する診断の `.stderr` を同名で対に置く。

- `fail/`: ルールが違反を報告する入力。`.stderr` は出るべき診断そのもの
- `pass/`: ルールが何も報告しない入力。`.stderr` は空

`.stderr` はバイト列で比較するため、`.gitattributes` で改行を LF に固定している。

足す手順:

1. `fail/<名前>.rs` と `pass/<名前>.rs` を書く。外部 crate は使わず、必要な型はファイル内に定義する
2. 同名の `.stderr` を置く。`cargo test --locked` の失敗出力が保存先を示すので、内容を確かめて置き換える
3. 新しいルールなら `tests/ui.rs` にテスト関数を足す

## 使い方

[Releases](https://github.com/yuki-net/sf-lints/releases) に Linux と Windows（x86_64）のビルド済みバイナリと `SHA256SUMS` を置く。

```sh
sf-lint-cli --root <snowfairy のルート>
```

ソースから動かす場合:

```sh
cargo run --locked -p sf-lint-cli -- --root <snowfairy のルート>
cargo run -p sf-lint-cli -- --list-rules
```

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

sf-lint-cli:

1. `crates/sf-lint-cli/src/rules/<rule_id>.rs` に `Rule` 実装と `ID` を書く。対象 crate は sf-lint-spec から判定する
2. `src/rules/mod.rs` の `RULES` と `rule_ids()` に足す
3. `docs/rules/<rule_id>.md` を 4 見出し（`## What it does` / `## Why` / `## Bad` / `## How to fix`）で書く
4. `tests/` に違反ケースと準拠ケースを足す

sf-dylint:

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

## リリース

1. ルートの `Cargo.toml` の `[workspace.package].version` と `crates/sf-dylint/Cargo.toml` の `version` を上げる
2. main にマージしてから `v<version>` のタグを push する。`release.yml` がバイナリを添付した Release を作る
