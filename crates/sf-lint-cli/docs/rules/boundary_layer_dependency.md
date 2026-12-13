# boundary_layer_dependency

## What it does

workspace の member crate の依存（通常・開発・ビルド・target 別）が、層の依存方向に沿うかを検査する。
層と許可する向きは `sf-lint-spec` の `Role::allowed_dependencies` が持つ。あわせて次も検査する。

- 役割が未登録の crate
- Client 共通層の `windows` / `raw-window-handle` 依存
- 画面を持たない層の `gpui` / `gpui-pre` / `rfd` 依存
- Host 側の crate（`HOST_CRATES`）から機能 crate（`FEATURE_CRATES`）への依存のうち
  `default-features = false` を書いていないもの
- 機能 crate（`FEATURE_CRATES`）から infrastructure への依存のうち `optional = true` を
  書いていないもの
- 参照できる module を限定した依存（`MODULE_LIMITED_DEPENDENCIES`）の範囲外の参照

## Why

依存が逆向きになると、下の層が上の層の都合で壊れ、拡張や Host を単独でビルドできなくなる。
Host 側の crate が機能 crate を既定 feature のまま引くと、client 側の実装と一緒に GPUI が
Host のバイナリへ入る。逆に機能 crate が Host の実装（infrastructure）を既定 feature のまま
引くと、client と wasm のビルドへ Host の実装が入る。どちらも層の許可だけでは表せないので、
依存の書き方まで検査する。

## Bad

```toml
# crates/sf-protocol/Cargo.toml
[dependencies]
ext-git-contract = { path = "../../external-extensions/git-contract" }
```

```toml
# crates/sf-host/Cargo.toml
[dependencies]
sf-terminal = { path = "../sf-terminal" }
```

## How to fix

- 依存を逆向きにせず、共有する契約を下の層（models / protocol）へ移して参照させる。
- 新しい crate は `sf-lint-spec` に役割を登録する。
- Host 側の crate から機能 crate を参照するときは `default-features = false, features = ["host"]`
  で依存する。
- 機能 crate が Host 側の実装を参照するときは `optional = true` にして、`host` feature
  だけで有効にする（`host = ["dep:sf-host-platform"]` のように feature へ書く）。
- 例外ファイルは持たない。依存方向そのものを直す。
