# common_no_mechanical_split

## What it does

責務を表さないファイル名の `.rs` を検出する。`part1.rs`・`window_part3.rs`・`rest.rs`・`misc.rs`・`helpers.rs`・`utils.rs` など（`sf-lint-spec` の `is_mechanical_name`）。

## Why

行数の上限に合わせてファイルを機械的に割ると、`part1` と `part2` のどちらに何があるかが名前から分からず、変更のたびに全体を読むことになる。分割は責務ごとに行い、その責務の名前を付ける。`helpers` や `utils` は何でも入るため、同じ問題を別の形で起こす。

## Bad

```text
crates/sf-app-workbench/src/ui/features/settings/part1.rs
crates/sf-app-workbench/src/ui/features/settings/part2.rs
crates/sf-files/src/utils.rs
```

## How to fix

- ファイルの中身を責務で分け、責務を表す名前を付ける（例: `settings_page.rs` / `settings_form.rs`）。
- `utils` / `helpers` の中身は、使う側のモジュールか、型ごとの `impl` を置くファイルへ移す。
- 行数の上限（`common_max_file_lines`）のために割らない。責務で割れば、上限は自然に守れる。
- 例外ファイルは持たない。
