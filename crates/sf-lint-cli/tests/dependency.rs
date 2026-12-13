//! 層の依存方向と、共通型の crate の言語データ分離。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use sf_lint_cli::Diagnostic;
use support::{diagnostics, hits, manifest};

const RULE: &str = "boundary_layer_dependency";

/// `(crate ディレクトリ, package 名, 依存)` から workspace を組み立てて違反を返す。
fn layer_messages(crates: &[(&str, &str, &[&str])]) -> Vec<String> {
    let files = crates
        .iter()
        .map(|(directory, name, dependencies)| {
            (
                format!("{directory}/Cargo.toml"),
                manifest(name, dependencies),
            )
        })
        .collect::<Vec<_>>();
    let borrowed = files
        .iter()
        .map(|(path, content)| (path.as_str(), content.as_str()))
        .collect::<Vec<_>>();
    messages(&hits(&diagnostics(&borrowed), RULE))
}

fn messages(found: &[&Diagnostic]) -> Vec<String> {
    found
        .iter()
        .map(|diagnostic| diagnostic.message.clone())
        .collect()
}

/// `from` が `to` へ依存する 2 crate の workspace の違反。
fn edge(from: &str, to: &str) -> Vec<String> {
    let name = |directory: &str| directory.rsplit('/').next().unwrap().to_string();
    let (source, target) = (name(from), name(to));
    layer_messages(&[(from, &source, &[&target]), (to, &target, &[])])
}

#[test]
fn allowed_directions_pass() {
    for (from, to) in [
        ("crates/sf-host", "crates/sf-protocol"),
        ("crates/sf-editor", "crates/sf-workspace"),
        ("crates/sf-app", "crates/sf-host"),
        ("crates/sf-app-desktop", "crates/sf-host"),
        ("crates/sf-app-web", "crates/sf-app-extensions"),
        ("crates/sf-app-persistence", "crates/sf-app-shell"),
        ("crates/sf-client", "crates/sf-protocol"),
        (
            "crates/sf-host-local-terminal",
            "external-extensions/git-contract",
        ),
        (
            "external-extensions/git-state",
            "external-extensions/git-contract",
        ),
    ] {
        assert_eq!(edge(from, to), Vec::<String>::new(), "{from} -> {to}");
    }
}

#[test]
fn reverse_directions_are_flagged() {
    for (from, to) in [
        ("crates/sf-protocol", "crates/sf-editor"),
        ("crates/sf-protocol", "external-extensions/git-contract"),
        ("crates/sf-client", "crates/sf-host-platform"),
        ("crates/sf-editor", "crates/sf-host"),
        ("crates/sf-app-launcher", "crates/sf-host-platform"),
        ("crates/sf-workspace", "crates/sf-editor"),
        // 機能 crate への依存を許すのは `HOST_CRATES` だけで、他の層は層の方向で判定する。
        ("crates/sf-host-runtime", "crates/sf-terminal"),
        (
            "external-extensions/git-contract",
            "external-extensions/example-host",
        ),
    ] {
        assert_eq!(edge(from, to).len(), 1, "{from} -> {to}");
    }
}

#[test]
fn unclassified_crates_are_flagged() {
    for directory in [
        "features/unknown",
        "crates/sf-unknown",
        "external-extensions/example-mystery",
    ] {
        let found = layer_messages(&[(directory, "mystery", &[])]);
        assert_eq!(found.len(), 1, "{directory}");
        assert!(found[0].contains(directory));
    }
}

#[test]
fn headless_layers_cannot_depend_on_client_packages() {
    for directory in [
        "crates/sf-host",
        "crates/sf-host-runtime",
        "crates/sf-app-persistence",
        "crates/sf-web-server",
        "crates/sf-app-core",
    ] {
        let found = layer_messages(&[(directory, "krate", &["gpui", "gpui-pre", "rfd"])]);
        assert_eq!(found.len(), 3, "{directory}");
    }
}

#[test]
fn client_common_layers_cannot_depend_on_os_packages() {
    for directory in [
        "crates/sf-workspace",
        "crates/sf-ui-kit",
        "crates/sf-app-shell",
        "crates/sf-app-ui-kit",
        "crates/sf-app-core",
    ] {
        let found = layer_messages(&[(directory, "krate", &["windows", "raw-window-handle"])]);
        assert_eq!(found.len(), 2, "{directory}");
    }
}

#[test]
fn app_core_cannot_depend_on_rendering_or_os_packages() {
    let found = layer_messages(&[(
        "crates/sf-app-core",
        "sf-app-core",
        &["gpui", "gpui-pre", "windows", "raw-window-handle"],
    )]);
    assert_eq!(found.len(), 4);
    // snowfairy は `package` で別名を付けて依存する。別名でも同じ package として扱う。
    let aliased = diagnostics(&[(
        "crates/sf-app-core/Cargo.toml",
        "[package]\nname = \"sf-app-core\"\n\n[dependencies]\n\
         gpui_preview = { package = \"gpui-pre\", version = \"=0.3.9\" }\n",
    )]);
    assert_eq!(hits(&aliased, RULE).len(), 1);
}

#[test]
fn host_crates_need_default_features_disabled_for_feature_crates() {
    let check = |dependency: &str| {
        let content = format!("[package]\nname = \"sf-host\"\n\n[dependencies]\n{dependency}\n");
        let found = diagnostics(&[
            ("crates/sf-host/Cargo.toml", &content),
            (
                "crates/sf-terminal/Cargo.toml",
                &manifest("sf-terminal", &[]),
            ),
        ]);
        messages(&hits(&found, RULE))
    };
    assert!(
        check(
            "sf-terminal = { path = \"../sf-terminal\", default-features = false, \
             features = [\"host\"] }"
        )
        .is_empty()
    );
    for dependency in [
        "sf-terminal = { path = \"../sf-terminal\" }",
        "sf-terminal = { path = \"../sf-terminal\", features = [\"host\"] }",
        "sf-terminal = { path = \"../sf-terminal\", default-features = true }",
        "sf-terminal = \"1\"",
    ] {
        let found = check(dependency);
        assert_eq!(found.len(), 1, "{dependency}");
        assert!(
            found[0].contains("default-features = false が必須"),
            "{dependency}"
        );
    }
}

#[test]
fn feature_crates_need_optional_for_infrastructure_dependencies() {
    let check = |dependency: &str| {
        let content = format!(
            "[package]
name = \"sf-terminal\"

[dependencies]
{dependency}
"
        );
        let found = diagnostics(&[
            ("crates/sf-terminal/Cargo.toml", &content),
            (
                "crates/sf-host-platform/Cargo.toml",
                &manifest("sf-host-platform", &[]),
            ),
        ]);
        messages(&hits(&found, RULE))
    };
    assert!(
        check("sf-host-platform = { path = \"../sf-host-platform\", optional = true }").is_empty()
    );
    for dependency in [
        "sf-host-platform = { path = \"../sf-host-platform\" }",
        "sf-host-platform = { path = \"../sf-host-platform\", optional = false }",
    ] {
        let found = check(dependency);
        assert_eq!(found.len(), 1, "{dependency}");
        assert!(found[0].contains("optional = true が必須"), "{dependency}");
    }
}

#[test]
fn crates_outside_workspace_members_are_ignored() {
    let found = diagnostics(&[
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/sf-protocol\"]\n",
        ),
        (
            "crates/sf-protocol/Cargo.toml",
            &manifest("sf-protocol", &[]),
        ),
        ("tests/fixtures/sample/Cargo.toml", &manifest("sample", &[])),
    ]);
    assert!(hits(&found, RULE).is_empty());
}

#[test]
fn launcher_may_reference_only_app_identity() {
    let check = |source: &str| {
        let found = diagnostics(&[
            (
                "crates/sf-app-launcher/Cargo.toml",
                &manifest("sf-app-launcher", &["sf-protocol"]),
            ),
            (
                "crates/sf-protocol/Cargo.toml",
                &manifest("sf-protocol", &[]),
            ),
            ("crates/sf-app-launcher/src/lib.rs", source),
        ]);
        messages(&hits(&found, RULE))
    };
    assert!(check("pub use sf_protocol::app_identity::LAUNCHER;\n").is_empty());
    for source in [
        "pub use sf_protocol::document::DocumentId;\n",
        "use sf_protocol as protocol;\nfn f() { protocol::document::open(); }\n",
    ] {
        let found = check(source);
        assert_eq!(found.len(), 1, "{source}");
        assert!(found[0].contains("sf-protocol::app_identity だけを参照できる"));
    }
}

fn language(path: &str, source: &str) -> Vec<String> {
    let found = diagnostics(&[(path, source)]);
    messages(&hits(&found, "protocol_no_language_data"))
}

#[test]
fn common_types_cannot_read_language_resources() {
    let path = "crates/sf-protocol/src/lib.rs";
    let code = "// 読み込みは sf-ui-kit が所有する（assets/locales）\nconst L: &str = \"ja-JP\";\n";
    assert!(language(path, code).is_empty());
    for source in [
        "const M: &str = \"assets/locales/ja-JP/manifest.json\";\n",
        "fn locales() { fs::read_dir(\"assets/locales\"); }\n",
    ] {
        assert_eq!(language(path, source).len(), 1, "{source}");
    }
}

#[test]
fn common_types_cannot_embed_language_packs() {
    let path = "crates/sf-protocol/src/lib.rs";
    for source in [
        "fn p(manifest: &str) { LocalePack::from_json(manifest, &[]); }\n",
        "fn p() { Payload::from_json(\"{}\"); }\n",
    ] {
        assert!(language(path, source).is_empty(), "{source}");
    }
    for source in [
        "fn p() { LocalePack::from_json(include_str!(\"ja-JP.json\"), &[]); }\n",
        "const PACK: &str = include_str!(\"ja-JP.json\");\nfn p() { LocalePack::from_json(PACK, &[]); }\n",
    ] {
        assert_eq!(language(path, source).len(), 1, "{source}");
    }
    let owner = "fn p() { LocalePack::from_json(include_str!(\"ja-JP.json\"), &[]); }\n";
    assert!(language("crates/sf-ui-kit/src/localization.rs", owner).is_empty());
}
