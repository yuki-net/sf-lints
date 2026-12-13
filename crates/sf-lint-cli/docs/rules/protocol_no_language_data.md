# protocol_no_language_data

## What it does

`crates/sf-protocol` のソースが、言語リソース（`assets/locales`）の path を書いていないか、
言語パックのデータを `LocalePack::from_json` へ埋め込んでいないかを検査する。

## Why

共通型の crate が持つのは、言語コード・メッセージキー・検証型だけ。文言の所有者は `sf-ui-kit` で、
外部拡張は自分の pack を持つ。

## Bad

```rust
const PACK: &str = include_str!("ja-JP.json");

fn packs() -> LocalePack {
    LocalePack::from_json(PACK, &[]).unwrap()
}
```

## How to fix

- 文言データと読み込みは `sf-ui-kit`（または拡張側）へ移す。
- 共通型は、呼び出し側が渡した文字列を検証するだけにする。
