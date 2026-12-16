# boundary_module_direction

## What it does

標準モジュールを強制する種別（`contract` と `extension-worker` 以外。`Kind::enforces_module_shape`）の crate で、`src/<module>/` の中から `crate::<別のモジュール>` を参照するとき、参照先が同じ順位以上の層になっていないかを検査する。

順位は `model`(0) < `port`(1) < `service`(2) < `adapter` = `state`(3) < `view`(4) < `wiring`(5)（`sf-lint-spec` の `STANDARD_MODULES`）。低い順位のモジュールだけを参照できる。同じ順位の別モジュール（`adapter` と `state`）も互いに参照できない。

## Why

下の層が上の層を参照すると、描画の都合が値の定義へ、OS の都合が状態へ入り込む。方向を順位だけで決めておけば、層ごとの `if` を書かずに、どの crate でも同じ規則で逆流を落とせる。

## Bad

```rust
// src/model/row.rs
use crate::view::RowStyle;
```

```rust
// src/state/store.rs
fn open() { crate::adapter::open_file(); }
```

## How to fix

- 共有する型を、順位の低いモジュール（`model` / `port`）へ移す。
- 上の層の処理が必要なら、`port` に trait を置いて下の層から呼び、実装は `adapter` や `view` 側で注入する。
- `state` と `adapter` の両方に必要な値は `model` へ下ろす。
- 例外ファイルは持たない。
