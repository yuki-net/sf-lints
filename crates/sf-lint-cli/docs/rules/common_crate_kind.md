# common_crate_kind

## What it does

workspace の member crate が、種別を宣言し、その宣言が妥当かを検査する。

- `Cargo.toml` に `[package.metadata.snowfairy] kind = "..."` があること
- `kind` が既知の種別であること（`sf-lint-spec` の `Kind::ALL`）
- crate 名の接頭辞と種別が両立すること（`sf-host*` は host 側、`sf-app*` は app 側、`sf-extension*` は `extension-worker` か `contract`、接頭辞なしは `contract` / `client` / `feature` / `app-kit`）
- 標準モジュールを強制する種別（`contract` と `extension-worker` 以外。`Kind::enforces_module_shape`）の `src/` 直下が、標準モジュール（`model` / `port` / `service` / `adapter` / `state` / `view` / `wiring`）と crate の入口だけであること

## Why

依存方向と crate 内の形は、種別ごとに決める。crate 名の一覧を lint 側に持つと、crate を足すたびに別リポジトリの一覧がずれる。種別を crate 自身に宣言させ、名前の接頭辞と突き合わせれば、一覧を持たずに、緩い種別を名乗る抜け道も塞げる。

標準モジュールを決めておくと、同じ種別の crate はどれも同じ書き方になり、モジュールの順位から参照方向（`boundary_module_direction`）を機械的に検査できる。

## Bad

```toml
# crates/sf-terminal/Cargo.toml
[package]
name = "sf-terminal"
```

```toml
[package.metadata.snowfairy]
kind = "host-runtime"   # sf-terminal は接頭辞なし。host-runtime は名乗れない
```

```text
crates/sf-terminal/src/engine/   # 標準モジュールではない
```

## How to fix

- `[package.metadata.snowfairy]` に `kind = "..."` を書く。種別は出力に列挙される。
- 接頭辞と合わないときは、種別ではなく crate の役割を見直し、名前が実態と違うなら crate を改名する。
- 標準モジュールにないディレクトリは、責務に合うモジュール（`model` / `port` / `service` / `adapter` / `state` / `view` / `wiring`）へ移す。当てはまらない責務は別の機能 crate に分ける。
- 例外ファイルは持たない。標準形を強制する種別を広げるときは、`sf-lint-spec` の `Kind::enforces_module_shape` を直す。
