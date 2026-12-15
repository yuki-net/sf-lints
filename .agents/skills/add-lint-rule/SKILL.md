---
name: add-lint-rule
description: sf-lints に lint ルールや構成検査を足す・移す・広げるときに使う。実装先（標準 Clippy / sf-lint-cli / sf-dylint / snowfairy 側 CI）の判定、対象 crate の指定、命名、完了チェックリストを持つ。
---

# add-lint-rule

ルールを書き始める前に、手順 1 の判定を必ず通す。判定結果と理由は PR 本文に書く。

## 1. 実装先を決める

上から順に問い、最初に「はい」になった場所に実装する。下の手段ほど CI が重いので、先の手段で足りるものを後ろに回さない。

1. **標準の Clippy / rustc lint で表せるか。** `disallowed_methods`・`disallowed_types` の設定で足りる場合も含む。はいなら sf-lints には足さず、snowfairy の `Cargo.toml`（`[workspace.lints]`）か `clippy.toml` に設定する。
2. **構文木・`Cargo.toml`・path・テキストだけで判定できるか。** ディレクトリ構成、依存方向、行数、コメント、識別子、`use` の path が該当する。はいなら `crates/sf-lint-cli`。
3. **rustc の解決結果（型・trait 実装・HIR・データフロー）が要るか。** 同名の別関数と区別する、trait の実装かどうかを見る、値の流れを追う検査が該当する。はいなら `crates/sf-dylint`。
4. **Git の差分・PR・リポジトリ運用を見るか。** 保護パス、PR メタデータ、コミットの形式が該当する。はいなら sf-lints には足さず、snowfairy 側の CI（`tools/checks/`）に置く。

lint にする前に、型や API の設計でその誤り自体を書けなくできないかも確かめる。できるなら lint を足さない。

sf-lints に Python は持ち込まない。実装は Rust の `sf-lint-cli`（stable）と `sf-dylint`（nightly）だけにする。

## 2. 対象 crate を決める

新しいルールは、各 crate が `Cargo.toml` で宣言する種別（`[package.metadata.snowfairy] kind`）を `crates/sf-lint-spec/src/kind.rs` の `Kind` から引く。ルールの中にも `sf-lint-spec` にも crate 名の一覧を足さない。種別ごとの依存の許可表と標準モジュールの順位もこのファイルだけが持つ。次の表のうち `Role` を使うものは、種別へ移行するまで残る旧い入口。

| 使うもの | 用途 |
| --- | --- |
| `CRATES`・`Role` | `crates/sf-*` の役割で絞る |
| `EXTENSION_ROLES` | `external-extensions/<機能>-<役割>` を役割で絞る |
| `role_of_directory` | manifest や path から役割を引く（`sf-lint-cli`） |
| `role_of_crate` | 解析中の crate 名から役割を引く（`sf-dylint`） |
| `FEATURE_CRATES`・`CONTRACT_CRATES` | 機能 crate・契約 crate を対象にする |

- 対象外の crate は、ルールの先頭で読み飛ばす。
- 必要な分類が無ければ、ルール側ではなく `sf-lint-spec` に足してテストする。
- 役割が未登録の crate は、`sf-dylint` では対象のまま扱う（UI テストの fixture は未登録の crate 名でコンパイルされる）。`crates/sf-dylint/src/scope.rs` の書き方に合わせる。
- Snowfairy 側で crate が増えていないか、`ls <snowfairy>/crates <snowfairy>/external-extensions` と `CRATES` を突き合わせる。

## 3. 名前を決める

ID は `<対象>_<禁止すること>` の snake_case にする。同じ対象には同じ接頭辞を使う。

| 接頭辞 | 対象 |
| --- | --- |
| `common_` | 全ソース |
| `feature_` | 機能 crate |
| `protocol_` | 契約 crate |
| `state_` | 状態の層 |
| `view_`・`ui_` | view の層・描画 |
| `boundary_` | 層をまたぐ境界 |

どれにも当たらなければ、対象を表す接頭辞を足してこの表を更新する。

| 場所 | 書き方 | 例 |
| --- | --- | --- |
| ID、`src/<id>.rs`、`docs/rules/<id>.md`、テスト関数 | snake_case | `ui_no_notify_in_render` |
| dylint の lint 定数 | SCREAMING_SNAKE_CASE | `UI_NO_NOTIFY_IN_RENDER` |
| `sf-dylint/fixtures/<rule>/`、snowfairy の `RULES` | kebab-case | `ui-no-notify-in-render` |

## 4. 実装する

### sf-lint-cli

1. `crates/sf-lint-cli/src/rules/<id>.rs` に `ID` と `Rule` 実装を書く。ソースは `context.workspace`、構文木は `context.syntax` から取る（解析できないファイルを握り潰さない）。
2. `src/rules/mod.rs` の `mod`・`RULES`・`rule_ids()` に足す。
3. `tests/` に、違反を検出するケースと準拠した入力を通すケースを対で足す。対象外の crate を読み飛ばすケースも足す。
4. `cargo run -p sf-lint-cli -- --root <snowfairy>` で現状の違反件数を確かめる。

### sf-dylint

1. `crates/sf-dylint/src/<id>.rs` に `dylint_linting::declare_lint!` と lint pass を書く。
2. `src/lib.rs` の `mod`・`register_lints` の `register_lints(&[...])`・`__register_late_lint_pass!` に足す。
3. `fixtures/<rule>/fail/` と `pass/` に `.rs` と `.stderr` を同名で対に置く。外部 crate は使わず、必要な型はファイル内に定義する。`pass` の `.stderr` は空にする。
4. `tests/ui.rs` にテスト関数を足す。
5. ルールではない共有 module を足すときは、`tests/catalog.rs` の `SHARED_MODULES` に登録する。

## 5. 完了チェックリスト

- [ ] 手順 1 の判定結果と理由を PR 本文に書いた
- [ ] 対象 crate を `sf-lint-spec` から引き、対象外を読み飛ばしている
- [ ] ID が接頭辞の規約に沿い、file 名・`ID`・文書名が一致する
- [ ] `docs/rules/<id>.md` を `## What it does` / `## Why` / `## Bad` / `## How to fix` の順で書いた
- [ ] 違反ケースと準拠ケースの両方がある（違反ケースが無いルールは入れない）
- [ ] 違反の出力に直し方（help）がある。help には、何をどこへ移すか・どの語彙から選ぶかまで書く
- [ ] 対象になる path と対象外の path を、テストで対にして固定した
- [ ] 例外ファイル・allowlist を足していない（適用する種別を広げて導入する）
- [ ] `README.md` のルール一覧に足した
- [ ] ルートで `cargo fmt --all -- --check`・`cargo clippy --locked --all-targets -- -D warnings`・`cargo test --locked` が通る
- [ ] `crates/sf-dylint` で同じ 3 つが通る
- [ ] snowfairy に適用したときの違反件数を確かめ、違反があれば直し方を決めた
- [ ] snowfairy への反映が要ることを PR に書いた（新しい tag の参照と、dylint ルールなら `tools/ci/routes/dylint.py` の `RULES`）
