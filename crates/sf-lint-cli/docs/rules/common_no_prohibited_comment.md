# common_no_prohibited_comment

## What it does

`.rs` / `.ts` / `.tsx` / `.js` / `.jsx` / `.mjs` / `.cjs` / `.py` の行コメントから、次を検査する。

- Issue 番号の無い `TODO` / `FIXME` / `HACK` / `XXX`
- 残さない言い回し（先送り・仮の対応を表す語と `workaround`）
- コメントアウトされたコード（全行コメントで、日本語を含まず、宣言や制御の形状を持つ行）

安全根拠（SAFETY）とツール制御指示を含む行は対象外。ブロックコメントと docstring は走査しない。

## Why

説明は型・定数・テスト名・構造で表す。追跡できないメモと古いコードは、読み手を誤らせる。

## Bad

```rust
// TODO: 直す
// let previous = load(path);
```

## How to fix

- コメントを消す。履歴は git にあるため、コメントアウトは復活させない。
- 残す判断は、Issue 番号と解除条件を書く（`TODO #123: ...`）。
