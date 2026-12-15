//! 共通型の crate の言語データ分離。

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use support::{diagnostics, hits};

fn language(path: &str, source: &str) -> Vec<String> {
    let found = diagnostics(&[(path, source)]);
    hits(&found, "protocol_no_language_data")
        .iter()
        .map(|diagnostic| diagnostic.message.clone())
        .collect()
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
