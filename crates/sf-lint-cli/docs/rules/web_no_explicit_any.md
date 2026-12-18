# web_no_explicit_any

## What it does

TypeScript（`.ts`・`.tsx`）で、型の位置に `any` を書く書き方を検査する（`: any`・`as any`・`<any>`・`| any` など）。
コメントと文字列の中は対象外。生成された型宣言（`.d.ts`）も対象外。

## Why

`tsconfig` の `strict` は、暗黙の `any` を止めるが、明示した `any` は止めない。`any` を通った値は型検査が効かず、
形が変わっても気付けない。

## Bad

```ts
const payload: any = JSON.parse(text);
payload.hosts.forEach(connect);
```

## How to fix

- 値の形が分かるなら、`interface` / `type` を書いてその型にする。
- 外から来て形が分からない値（`JSON.parse` の結果など）は `unknown` で受け、型ガード（`typeof`・`in`・検証関数）で絞ってから使う。
