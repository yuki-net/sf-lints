//! 標準モジュールが触ってよいものの制限（GPUI と直接 I/O）。
//!
//! どのモジュールに何を禁じるかは `sf_lint_spec::kind::module_purity` の表だけが持つ。

use sf_lint_spec::kind::{IoLevel, Kind, Purity, STANDARD_MODULES, module_purity};

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, util};

pub const ID: &str = "boundary_module_purity";

const GPUI_ROOTS: &[&str] = &["gpui", "gpui_component"];

const RESOURCE_ROOTS: &[&str] = &[
    "std::fs",
    "std::net",
    "std::process",
    "tokio::fs",
    "tokio::net",
    "tokio::process",
];

/// `std::net` の中でも I/O を伴わない値の型。
const NET_VALUE_TYPES: &[&str] = &[
    "IpAddr",
    "Ipv4Addr",
    "Ipv6Addr",
    "SocketAddr",
    "SocketAddrV4",
    "SocketAddrV6",
    "AddrParseError",
];

const STREAM_ROOTS: &[&str] = &["std::io", "tokio::io"];

/// `std::*` / `tokio::*` の glob import で持ち込まれる I/O の名前。
const RESOURCE_NAMES: &[&str] = &["fs", "net", "process"];

fn is_io_root(prefix: &str, level: IoLevel) -> bool {
    RESOURCE_ROOTS.contains(&prefix) || (level == IoLevel::All && STREAM_ROOTS.contains(&prefix))
}

fn is_io_name(name: &str, level: IoLevel) -> bool {
    RESOURCE_NAMES.contains(&name) || (level == IoLevel::All && name == "io")
}

pub struct ModulePurity;

pub static RULE: ModulePurity = ModulePurity;

impl Rule for ModulePurity {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for file in context.workspace.files() {
            let start = diagnostics.len();
            let path = file.relative();
            if !util::under(path, "crates") || !util::is_rust(path) {
                continue;
            }
            let kind = context
                .workspace
                .crate_of(path)
                .and_then(|krate| krate.kind());
            // 描画しない種別は、標準モジュールの外（`lib.rs` など）も含む crate 全体で GPUI を禁じる。
            let destination = kind.and_then(Kind::gpui_destination);
            let (module, mut purity) = match (purity_of(context, path), destination) {
                (Some(found), _) => found,
                (None, Some(_)) => (
                    "crate 直下",
                    Purity {
                        gpui: true,
                        io: IoLevel::Allowed,
                    },
                ),
                (None, None) => continue,
            };
            purity.gpui |= destination.is_some();
            let Some(syntax) = context.syntax(file) else {
                continue;
            };
            if purity.io != IoLevel::Allowed {
                diagnostics.extend(io_diagnostics(file.relative(), syntax, module, purity.io));
            }
            if purity.gpui {
                diagnostics.extend(gpui_diagnostics(
                    file.relative(),
                    syntax,
                    module,
                    kind,
                    destination,
                ));
            }
            // `tests/state.rs` や `adapter/x/state.rs` のように、ファイル名が標準モジュール名と重なっているだけの場合。
            let renamed = !util::has_directory(path, module)
                && (util::has_directory(path, "tests")
                    || STANDARD_MODULES
                        .iter()
                        .any(|(other, _)| *other != module && util::has_directory(path, other)));
            if renamed {
                for diagnostic in &mut diagnostics[start..] {
                    diagnostic.hint = format!(
                        "`{module}.rs` は `{module}` モジュールとして検査される。中身が {module} でなければ役割で名付け直す（テストなら確かめる内容で、例: `{module}_restore.rs`）"
                    );
                }
            }
        }
        diagnostics
    }
}

/// path が属する標準モジュールと、その禁止事項。ディレクトリ（`state/`）とファイル（`state.rs`）の
/// どちらの module も対象にする。app-kit 種別の crate は全体を `view` とみなす。
fn purity_of(context: &CheckContext<'_>, path: &str) -> Option<(&'static str, Purity)> {
    let mut merged: Option<(&'static str, Purity)> = None;
    for (name, _) in STANDARD_MODULES {
        if !util::in_module(path, name) {
            continue;
        }
        merge(&mut merged, path, name, module_purity(name)?);
    }
    if context
        .workspace
        .crate_of(path)
        .is_some_and(|krate| krate.kind() == Some(Kind::AppKit))
    {
        merge(&mut merged, path, "view", module_purity("view")?);
    }
    merged
}

fn depth(path: &str, name: &str) -> Option<usize> {
    path.split('/')
        .collect::<Vec<_>>()
        .iter()
        .rposition(|part| *part == name || part.strip_suffix(".rs") == Some(name))
}

fn merge(
    slot: &mut Option<(&'static str, Purity)>,
    path: &str,
    name: &'static str,
    purity: Purity,
) {
    match slot {
        Some((current_name, current)) => {
            // path の中でいちばん内側のモジュール名で報告する（`adapter/x/state.rs` なら `state`）。
            if depth(path, name) > depth(path, current_name) {
                *current_name = name;
            }
            current.gpui |= purity.gpui;
            current.io = purity.io.max(current.io);
        }
        None => *slot = Some((name, purity)),
    }
}

fn gpui_diagnostics(
    path: &str,
    syntax: &syn::File,
    module: &str,
    kind: Option<Kind>,
    destination: Option<&'static str>,
) -> Vec<Diagnostic> {
    let mut matcher = util::Matcher::new(|parts: &[(String, proc_macro2::Span)]| {
        GPUI_ROOTS.contains(&parts[0].0.as_str())
    });
    matcher.scan(syntax);
    util::unique_lines(matcher.hits)
        .into_iter()
        .map(|(used, line, column)| {
            Diagnostic::new(
                ID,
                path,
                line,
                column,
                match (kind, destination) {
                    (Some(kind), Some(_)) => format!(
                        "`{}` 種別は描画しないので、`{module}` で GPUI の `{used}` を使えない",
                        kind.name()
                    ),
                    _ => format!("`{module}` が GPUI の `{used}` に依存している"),
                },
                destination.unwrap_or(
                    "GPUI を使う処理は view へ移す。この層は純粋な Rust にして単体テスト可能にし、GPUI 型は view 側で変換する",
                ),
            )
        })
        .collect()
}

fn io_diagnostics(path: &str, syntax: &syn::File, module: &str, level: IoLevel) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    // glob import は名前空間をまとめて持ち込むため、個別の path を書いていなくても
    // `fs::read` などが使える状態になる。glob 自体も違反にする。
    let mut globs = util::GlobImports::default();
    globs.scan(syntax);
    let mut glob_lines = std::collections::BTreeSet::new();
    let mut std_glob = false;
    let mut tokio_glob = false;
    for (prefix, line, column) in &globs.globs {
        let imports_io = is_io_root(prefix, level);
        if prefix == "std" {
            std_glob = true;
        } else if prefix == "tokio" {
            tokio_glob = true;
        } else if !imports_io {
            continue;
        }
        glob_lines.insert(*line);
        diagnostics.push(Diagnostic::new(
            ID,
            path,
            *line,
            *column,
            format!("`{module}` が `{prefix}::*` を glob import している"),
            "glob import をやめ、必要な型だけを import する（I/O は adapter へ移し、port 経由で受け取る）",
        ));
    }
    let mut matcher = util::Matcher::new(|parts: &[(String, proc_macro2::Span)]| {
        let prefix = util::prefix_of(parts);
        if is_io_root(&prefix, level) {
            let is_value = prefix == "std::net"
                && parts
                    .last()
                    .is_some_and(|(name, _)| NET_VALUE_TYPES.contains(&name.as_str()));
            return !is_value;
        }
        let name = parts[0].0.as_str();
        (std_glob || tokio_glob) && is_io_name(name, level)
    });
    matcher.scan(syntax);
    for (used, line, column) in util::unique_lines(matcher.hits) {
        if glob_lines.contains(&line) {
            continue;
        }
        diagnostics.push(Diagnostic::new(
            ID,
            path,
            line,
            column,
            format!("`{module}` が直接 I/O の `{used}` を使っている"),
            "I/O は adapter へ移して port（trait）の実装にし、この層は受け取った値だけを扱う",
        ));
    }
    diagnostics
}
