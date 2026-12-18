//! crate 間の依存方向（種別ごとの許可表）。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use support::{diagnostics, hits};

const RULE: &str = "boundary_layer_dependency";

/// `(ディレクトリ, package 名, 種別, 依存)` から workspace を組み立てて違反を返す。
fn found(crates: &[(&str, &str, &[&str])], extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut files = crates
        .iter()
        .map(|(name, kind, dependencies)| {
            (
                format!("crates/{name}/Cargo.toml"),
                with_kind(name, kind, dependencies),
            )
        })
        .collect::<Vec<_>>();
    files.extend(
        extra
            .iter()
            .map(|(path, content)| (path.to_string(), content.to_string())),
    );
    let borrowed = files
        .iter()
        .map(|(path, content)| (path.as_str(), content.as_str()))
        .collect::<Vec<_>>();
    let all = diagnostics(&borrowed);
    hits(&all, RULE)
        .iter()
        .map(|diagnostic| (diagnostic.message.clone(), diagnostic.hint.clone()))
        .collect()
}

fn with_kind(name: &str, kind: &str, dependencies: &[&str]) -> String {
    let dependencies = dependencies
        .iter()
        .map(|dependency| match dependency.split_once('|') {
            Some((name, options)) => format!("{name} = {{ version = \"1\", {options} }}\n"),
            None => format!("{dependency} = \"1\"\n"),
        })
        .collect::<String>();
    format!(
        "[package]\nname = \"{name}\"\n\n[package.metadata.snowfairy]\nkind = \"{kind}\"\n\n[dependencies]\n{dependencies}"
    )
}

fn messages(crates: &[(&str, &str, &[&str])]) -> Vec<String> {
    found(crates, &[])
        .into_iter()
        .map(|(message, _)| message)
        .collect()
}

#[test]
fn allowed_directions_pass() {
    let cases: &[(&str, &str, &str, &str, &str)] = &[
        (
            "sf-host",
            "host-composition",
            "sf-host-runtime",
            "host-runtime",
            "",
        ),
        (
            "sf-host-platform",
            "host-infra",
            "sf-host-runtime",
            "host-runtime",
            "",
        ),
        ("sf-app-shell", "app-shell", "sf-app-core", "app-core", ""),
        (
            "sf-app-workbench",
            "app-workbench",
            "sf-app-shell",
            "app-shell",
            "",
        ),
        (
            "sf-app-desktop",
            "app-entry",
            "sf-host",
            "host-composition",
            "",
        ),
        ("sf-app-core", "app-core", "sf-protocol", "contract", ""),
        (
            "sf-extension-worker",
            "extension-worker",
            "sf-extension-api",
            "contract",
            "",
        ),
    ];
    for (from, from_kind, to, to_kind, _) in cases {
        let found = messages(&[(from, from_kind, &[to]), (to, to_kind, &[])]);
        assert!(found.is_empty(), "{from} -> {to}: {found:?}");
    }
}

#[test]
fn reverse_directions_are_flagged_with_the_allowed_list() {
    let cases: &[(&str, &str, &str, &str)] = &[
        ("sf-protocol", "contract", "sf-host-runtime", "host-runtime"),
        (
            "sf-host-runtime",
            "host-runtime",
            "sf-host-platform",
            "host-infra",
        ),
        (
            "sf-host-remote",
            "host-transport",
            "sf-app-core",
            "app-core",
        ),
        (
            "sf-app-workbench",
            "app-workbench",
            "sf-host",
            "host-composition",
        ),
        (
            "sf-app-shell",
            "app-shell",
            "sf-app-workbench",
            "app-workbench",
        ),
        ("sf-ui-kit", "app-kit", "sf-app-shell", "app-shell"),
        ("sf-mcp", "feature", "sf-host-runtime", "host-runtime"),
        ("sf-editor", "feature", "sf-ui-kit", "app-kit"),
        ("sf-editor", "feature", "sf-app-shell", "app-shell"),
    ];
    for (from, from_kind, to, to_kind) in cases {
        let result = found(&[(from, from_kind, &[to]), (to, to_kind, &[])], &[]);
        assert_eq!(result.len(), 1, "{from} -> {to}: {result:?}");
        assert!(result[0].0.contains("禁止依存"), "{result:?}");
        assert!(result[0].1.contains("が依存できるのは"), "{result:?}");
    }
}

#[test]
fn undeclared_crates_are_left_to_the_kind_rule() {
    let files = [
        (
            "crates/sf-host/Cargo.toml",
            "[package]\nname = \"sf-host\"\n\n[dependencies]\nsf-app-core = \"1\"\n",
        ),
        (
            "crates/sf-app-core/Cargo.toml",
            "[package]\nname = \"sf-app-core\"\n",
        ),
    ];
    let all = diagnostics(&files);
    assert!(hits(&all, RULE).is_empty());
    assert_eq!(hits(&all, "common_crate_kind").len(), 2);
}

#[test]
fn headless_layers_cannot_depend_on_client_packages() {
    for (name, kind) in [
        ("sf-host", "host-composition"),
        ("sf-protocol", "contract"),
        ("sf-editor", "feature"),
    ] {
        let result = messages(&[(name, kind, &["gpui"])]);
        assert_eq!(result.len(), 1, "{name}");
        assert!(result[0].contains("描画しない"), "{result:?}");
    }
    assert!(messages(&[("sf-app-shell", "app-shell", &["gpui"])]).is_empty());
}

#[test]
fn client_common_layers_cannot_depend_on_os_packages() {
    for (name, kind) in [
        ("sf-app-shell", "app-shell"),
        ("sf-app-core", "app-core"),
        ("sf-ui-kit", "app-kit"),
    ] {
        let result = messages(&[(name, kind, &["windows"])]);
        assert_eq!(result.len(), 1, "{name}");
        assert!(result[0].contains("OS 固有依存"));
    }
    assert!(messages(&[("sf-app-desktop", "app-entry", &["windows"])]).is_empty());
}

#[test]
fn host_needs_default_features_disabled_for_feature_crates() {
    let bad = found(
        &[
            ("sf-host", "host-composition", &["sf-terminal"]),
            ("sf-terminal", "feature", &[]),
        ],
        &[],
    );
    assert_eq!(bad.len(), 1);
    assert!(bad[0].0.contains("default-features = false が必須"));
    let good = found(
        &[
            (
                "sf-host",
                "host-composition",
                &["sf-terminal|path = \"../sf-terminal\", default-features = false"],
            ),
            ("sf-terminal", "feature", &[]),
        ],
        &[],
    );
    assert!(good.is_empty(), "{good:?}");
}

#[test]
fn feature_needs_optional_for_host_infra() {
    let bad = found(
        &[
            ("sf-terminal", "feature", &["sf-host-platform"]),
            ("sf-host-platform", "host-infra", &[]),
        ],
        &[],
    );
    assert_eq!(bad.len(), 1);
    assert!(bad[0].0.contains("optional = true が必須"));
    let good = found(
        &[
            (
                "sf-terminal",
                "feature",
                &["sf-host-platform|optional = true"],
            ),
            ("sf-host-platform", "host-infra", &[]),
        ],
        &[],
    );
    assert!(good.is_empty(), "{good:?}");
}

#[test]
fn crates_outside_workspace_members_are_ignored() {
    let files: Vec<(&str, String)> = vec![
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/sf-protocol\"]\n".to_string(),
        ),
        (
            "crates/sf-protocol/Cargo.toml",
            with_kind("sf-protocol", "contract", &[]),
        ),
        (
            "crates/sf-host/Cargo.toml",
            with_kind("sf-host", "host-composition", &["sf-app-core"]),
        ),
    ];
    let borrowed = files
        .iter()
        .map(|(path, content)| (*path, content.as_str()))
        .collect::<Vec<_>>();
    assert!(hits(&diagnostics(&borrowed), RULE).is_empty());
}

#[test]
fn launcher_may_reference_only_app_identity() {
    let check = |source: &str| {
        found(
            &[
                ("sf-app-launcher", "app-launcher", &["sf-protocol"]),
                ("sf-protocol", "contract", &[]),
            ],
            &[("crates/sf-app-launcher/src/lib.rs", source)],
        )
        .into_iter()
        .map(|(message, _)| message)
        .collect::<Vec<_>>()
    };
    assert!(check("pub use sf_protocol::app_identity::LAUNCHER;\n").is_empty());
    for source in [
        "pub use sf_protocol::document::DocumentId;\n",
        "use sf_protocol as protocol;\nfn f() { protocol::document::open(); }\n",
    ] {
        let result = check(source);
        assert_eq!(result.len(), 1, "{source}");
        assert!(result[0].contains("sf-protocol::app_identity だけを参照できる"));
    }
}

#[test]
fn feature_reaching_rendering_kinds_is_told_where_the_screen_goes() {
    for (to, to_kind) in [("sf-ui-kit", "app-kit"), ("sf-app-shell", "app-shell")] {
        let result = found(&[("sf-editor", "feature", &[to]), (to, to_kind, &[])], &[]);
        assert_eq!(result.len(), 1, "{result:?}");
        assert!(result[0].1.contains("app-workbench"), "{result:?}");
    }
}
