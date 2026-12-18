//! リポジトリ全体のコードを読むルール（`#[path]`・同名公開型・コメント）。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use support::{diagnostics, hits, manifest};

#[test]
fn path_attributes_are_flagged_with_a_fix_for_each_shape() {
    let found = diagnostics(&[
        (
            "crates/sf-app/src/ui/lib.rs",
            "#[path = \"../../../tools/devtools/mod.rs\"]\nmod devtools;\n",
        ),
        (
            "crates/sf-app/src/state/mod.rs",
            "#[path = \"close.rs\"]\nmod close;\n#[path = \"web_host/state.rs\"]\nmod web_replica;\n",
        ),
        (
            "crates/sf-app/tests/search.rs",
            "#[path = \"search_cancel/mod.rs\"]\nmod search_cancel;\n",
        ),
        (
            "crates/sf-app/src/state/tree.rs",
            "#[path = \"close.rs\"]\nmod close;\n",
        ),
        ("crates/sf-app/src/state/plain.rs", "mod close;\n"),
        ("crates/sf-app/src/state/close.rs", "mod recovery;\n"),
    ]);
    let found = hits(&found, "common_no_path_attribute")
        .iter()
        .map(|diagnostic| (diagnostic.path.as_str(), diagnostic.hint.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(found.len(), 5, "{found:?}");
    assert!(found[0].1.starts_with("#[path] を消す"), "{found:?}");
    assert!(found[0].1.contains("`close/mod.rs` へ移して"), "{found:?}");
    assert!(!found[4].1.contains("子 module"), "{found:?}");
    assert!(
        found[1].1.starts_with("ファイルを `mod web_replica;`"),
        "{found:?}"
    );
    assert!(
        found[2].1.starts_with("ファイルを `mod close;`"),
        "{found:?}"
    );
    assert!(found[3].1.contains("crate として接続する"), "{found:?}");
    assert!(found[4].1.starts_with("#[path] を消す"), "{found:?}");
}

fn duplicates(files: &[(&str, &str)]) -> usize {
    hits(&diagnostics(files), "common_no_duplicate_type_name").len()
}

fn two_crates(first: &str, second: &str) -> usize {
    duplicates(&[
        (
            "external-extensions/alpha/contract/Cargo.toml",
            &manifest("alpha-contract", &[]),
        ),
        (
            "external-extensions/beta/contract/Cargo.toml",
            &manifest("beta-contract", &[]),
        ),
        ("external-extensions/alpha/contract/src/lib.rs", first),
        ("external-extensions/beta/contract/src/lib.rs", second),
    ])
}

#[test]
fn public_types_must_be_unique_across_packages() {
    let shared = "pub struct Shared;\n";
    assert_eq!(two_crates(shared, "pub struct Other;\n"), 0);
    assert_eq!(two_crates(shared, shared), 1);
    assert_eq!(
        two_crates(shared, "mod inner {\n    pub enum Shared {}\n}\n"),
        1
    );
    assert_eq!(
        two_crates(shared, "mod inner {\n    pub(crate) struct Shared;\n}\n"),
        0
    );
}

#[test]
fn consolidated_crates_are_scoped_by_module() {
    let count = |second: &str| {
        duplicates(&[
            (
                "crates/sf-protocol/Cargo.toml",
                &format!(
                    "{}\n[package.metadata.snowfairy]\nkind = \"contract\"\n",
                    manifest("sf-protocol", &[])
                ),
            ),
            ("crates/sf-protocol/src/terminal.rs", "pub struct Shared;\n"),
            ("crates/sf-protocol/src/document.rs", second),
        ])
    };
    assert_eq!(count("pub struct Shared;\n"), 1);
    assert_eq!(count("pub struct Other;\n"), 0);
}

#[test]
fn prohibited_comments_are_flagged_across_languages() {
    // このテスト自身が検査されても違反にならないように、記号は実行時に組み立てる。
    let slash = "/".repeat(2);
    let script = "x = 1\n# TODO: 直す\n";
    let rust = format!("fn main() {{}}\n{slash} 値を返す。\n{slash} let old = 1;\n");
    let web = format!("{slash} eslint-disable-next-line\nlet x = 1; {slash} あとで対応する\n");
    let skipped = format!("{slash} TODO: 外部\n");
    let found = diagnostics(&[
        ("tools/sub/bad.py", script),
        ("crates/sf-editor/src/lib.rs", &rust),
        ("web/main.ts", &web),
        ("vendor/skip.rs", &skipped),
        ("web/dist/bundle.js", &skipped),
    ]);
    let positions = hits(&found, "common_no_prohibited_comment")
        .iter()
        .map(|diagnostic| (diagnostic.path.as_str(), diagnostic.line))
        .collect::<Vec<_>>();
    assert_eq!(
        positions,
        [
            ("crates/sf-editor/src/lib.rs", 3),
            ("tools/sub/bad.py", 2),
            ("web/main.ts", 2),
        ]
    );
}

#[test]
fn include_of_sources_is_flagged_except_build_output() {
    let found = diagnostics(&[
        (
            "crates/sf-app/src/settings.rs",
            "include!(\"settings/fields.rs\");\n",
        ),
        (
            "crates/sf-app/src/nested.rs",
            "mod inner {\n    std::include! { \"inner/body.rs\" }\n}\n",
        ),
        (
            "crates/sf-app/src/generated.rs",
            "include!(concat!(env!(\"OUT_DIR\"), \"/bindings.rs\"));\nmod split {\n    include!(\n        concat!(env!(\"OUT_DIR\"), \"/shaders.rs\")\n    );\n}\n",
        ),
        (
            "crates/sf-app/src/assets.rs",
            "// include!(\"old.rs\") は使わない\nconst TEXT: &str = include_str!(\"text.txt\");\nconst DOC: &str = \"include!(x)\";\n",
        ),
    ]);
    let locations = hits(&found, "common_no_include_source")
        .iter()
        .map(|diagnostic| (diagnostic.path.as_str(), diagnostic.line))
        .collect::<Vec<_>>();
    assert_eq!(
        locations,
        [
            ("crates/sf-app/src/nested.rs", 2),
            ("crates/sf-app/src/settings.rs", 1),
        ]
    );
}

#[test]
fn untyped_json_is_flagged_only_in_state() {
    let found = diagnostics(&[
        (
            "crates/sf-app/src/state/panels.rs",
            "use serde_json::{Map, Value};\nfn read(value: serde_json::Value) {}\n",
        ),
        (
            "crates/sf-app/src/state.rs",
            "fn read(value: &serde_json::Value) {}\n",
        ),
        (
            "crates/sf-app/src/adapter/wire.rs",
            "fn parse(value: serde_json::Value) {}\n",
        ),
        (
            "crates/sf-app/src/state/typed.rs",
            "fn parse(text: &str) -> Result<Panel, serde_json::Error> { serde_json::from_str(text) }\n",
        ),
    ]);
    let locations = hits(&found, "state_no_untyped_json")
        .iter()
        .map(|diagnostic| (diagnostic.path.as_str(), diagnostic.line))
        .collect::<Vec<_>>();
    assert_eq!(
        locations,
        [
            ("crates/sf-app/src/state.rs", 1),
            ("crates/sf-app/src/state/panels.rs", 1),
            ("crates/sf-app/src/state/panels.rs", 2),
        ]
    );
}

#[test]
fn explicit_any_is_flagged_in_typescript_sources() {
    let found = diagnostics(&[
        (
            "web/src/main.ts",
            "let a: any = 1;\nconst b = value as any;\nconst c: Array<any> = [];\nfunction d(x: string | any) {}\n",
        ),
        (
            "web/src/clean.ts",
            "// any comment: any\nconst text = 'value: any';\nconst list = items.some((item) => item.any);\nlet u: unknown = 1;\nconst t = `as any`;\n",
        ),
        (
            "web/src/generated/wasm/snowfairy_ui.d.ts",
            "export function f(x: any): any;\n",
        ),
        (
            "web/scripts/prepare.mjs",
            "const x = /** @type {any} */ (y);\n",
        ),
    ]);
    let locations = hits(&found, "web_no_explicit_any")
        .iter()
        .map(|diagnostic| (diagnostic.path.as_str(), diagnostic.line))
        .collect::<Vec<_>>();
    assert_eq!(
        locations,
        [
            ("web/src/main.ts", 1),
            ("web/src/main.ts", 2),
            ("web/src/main.ts", 3),
            ("web/src/main.ts", 4),
        ]
    );
}
