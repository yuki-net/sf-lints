# sf-lints

SnowFairy 本体（`yuki-net/snowfairy`）専用の dylint ルール群。rustc の解決結果（HIR）が要る検査だけを置く。

本体の構造検査（ディレクトリ・依存方向・行数など、名前や path で判定できるもの）は本体側の `tools/lints/arch-checker` が持つ。このリポジトリは、本体からは公開 Git URL（タグまたはコミット固定）で参照する。

## 構成

```
src/<rule>.rs              # 1 ルール 1 ファイル。file 名（snake_case）と lint 名（kebab-case）を揃える
src/lib.rs                 # mod と register_lints への登録
fixtures/<rule>/fail/      # 違反の入力。.rs と同名の .stderr を対で置く
fixtures/<rule>/pass/      # 準拠の入力。同じく .stderr を対で置く
tests/ui.rs                # fixtures を dylint の UI テストとして走らせる
tests/catalog.rs           # 実装・登録・理由カタログの 1 対 1 整合
docs/rules/<rule>.md       # 理由カタログ（What it does / Why / Bad / How to fix）
```

## 開発

toolchain は `rust-toolchain.toml` の nightly（`rustc-dev` と `llvm-tools` を含む）に固定する。`rustup show` で揃う。

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

本体 workspace への適用は、本体側の `dylint` route（`tools/ci/routes/dylint.py`）が `cargo dylint --git <このリポジトリ> --tag <タグ> --all --workspace` で行う。

## ルールを足す

1. `src/<rule>.rs` に `declare_lint!` と lint pass を書く
2. `src/lib.rs` に `mod` と `register_lints` の登録を足す
3. `fixtures/<rule>/fail` と `pass` に `.rs` と `.stderr` を対で置き、`tests/ui.rs` にテストを足す
4. `docs/rules/<rule>.md` を 4 見出し（`## What it does` / `## Why` / `## Bad` / `## How to fix`）で書く
5. 本体側の `tools/ci/routes/dylint.py` の `RULES` に足し、新しいタグを切ってそれを本体から参照する

## 版の管理

- `dylint_linting` の版は、本体側の `cargo-dylint` / `dylint-link` の版と揃える（本体の `tools/ci/routes/dylint.py` の `VERSION` と一致させる）。
- 本体からはタグで固定する。タグを上げるときは本体側の PR で参照先を更新する。
