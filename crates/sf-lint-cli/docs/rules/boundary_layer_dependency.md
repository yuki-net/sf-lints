# boundary_layer_dependency

## What it does

workspace の member crate の依存（通常・開発・ビルド・target 別）が、層の依存方向に沿うかを検査する。
層と許可する向きは `sf-lint-spec` の `Role::allowed_dependencies` が持つ。あわせて次も検査する。

- 役割が未登録の crate
- Client 共通層の `windows` / `raw-window-handle` 依存
- 画面を持たない層の `gpui` / `rfd` 依存
- 参照できる module を限定した依存（`MODULE_LIMITED_DEPENDENCIES`）の範囲外の参照

## Why

依存が逆向きになると、下の層が上の層の都合で壊れ、拡張や Host を単独でビルドできなくなる。

## Bad

```toml
# crates/sf-protocol/Cargo.toml
[dependencies]
ext-git-contract = { path = "../../external-extensions/git-contract" }
```

## How to fix

- 依存を逆向きにせず、共有する契約を下の層（models / protocol）へ移して参照させる。
- 新しい crate は `sf-lint-spec` に役割を登録する。
- 例外ファイルは持たない。依存方向そのものを直す。
