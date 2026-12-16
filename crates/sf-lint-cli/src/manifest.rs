//! `Cargo.toml` の読み取り。依存の宣言行まで特定して、違反の位置に使う。

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::workspace::{DeclaredKind, Dependency};

/// ルート manifest の `[workspace].members`。
pub fn workspace_members(root: &Path) -> Result<Vec<String>, String> {
    let Some(value) = root_manifest(root)? else {
        return Ok(Vec::new());
    };
    Ok(value
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(|members| members.as_array())
        .into_iter()
        .flatten()
        .filter_map(|member| member.as_str().map(str::to_string))
        .collect())
}

fn root_manifest(root: &Path) -> Result<Option<toml::Value>, String> {
    let manifest = root.join("Cargo.toml");
    if !manifest.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&manifest)
        .map_err(|error| format!("{}: 読めない: {error}", manifest.display()))?;
    text.parse()
        .map(Some)
        .map_err(|error| format!("{}: TOML として壊れている: {error}", manifest.display()))
}

/// ルート workspace の `[workspace.dependencies]`（キー → package 名）。
/// `workspace = true` で継承した依存の実 package 名を解決するために使う。
pub fn workspace_defaults(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let Some(value) = root_manifest(root)? else {
        return Ok(BTreeMap::new());
    };
    let mut defaults = BTreeMap::new();
    if let Some(table) = value
        .get("workspace")
        .and_then(|workspace| workspace.get("dependencies"))
        .and_then(|dependencies| dependencies.as_table())
    {
        for (key, value) in table {
            let name = value
                .get("package")
                .and_then(|package| package.as_str())
                .unwrap_or(key);
            defaults.insert(key.clone(), name.to_string());
        }
    }
    Ok(defaults)
}

/// `[package.metadata.snowfairy] kind` の宣言と、その行。
pub fn declared_kind(manifest: &toml::Value, text: &str) -> Option<DeclaredKind> {
    let value = manifest
        .get("package")?
        .get("metadata")?
        .get("snowfairy")?
        .get("kind")?
        .as_str()?
        .to_string();
    let header = text
        .lines()
        .position(|line| line.trim() == "[package.metadata.snowfairy]");
    let line = header
        .and_then(|start| {
            text.lines()
                .enumerate()
                .skip(start + 1)
                .find(|(_, line)| line.trim_start().starts_with("kind"))
                .map(|(index, _)| index + 1)
        })
        .or_else(|| {
            text.lines()
                .position(|line| line.contains("snowfairy") && line.contains("kind"))
                .map(|index| index + 1)
        })
        .unwrap_or(1);
    Some(DeclaredKind { value, line })
}

/// `[dependencies]`・`[dev-dependencies]`・`[build-dependencies]`・
/// `[target.*.dependencies]` を平坦に集める。
pub fn dependencies(
    manifest: &toml::Value,
    text: &str,
    defaults: &BTreeMap<String, String>,
) -> Vec<Dependency> {
    let mut found = Vec::new();
    for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
        collect_table(manifest.get(key), key, text, defaults, &mut found);
    }
    if let Some(targets) = manifest.get("target").and_then(|target| target.as_table()) {
        for (target, value) in targets {
            for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
                let table = format!("target.{target}.{key}");
                collect_table(value.get(key), &table, text, defaults, &mut found);
            }
        }
    }
    found
}

fn collect_table(
    table: Option<&toml::Value>,
    table_name: &str,
    text: &str,
    defaults: &BTreeMap<String, String>,
    found: &mut Vec<Dependency>,
) {
    let Some(table) = table.and_then(|table| table.as_table()) else {
        return;
    };
    for (key, value) in table {
        let name = if let Some(package) = value.get("package").and_then(|package| package.as_str())
        {
            package
        } else if value
            .get("workspace")
            .and_then(|workspace| workspace.as_bool())
            .unwrap_or(false)
        {
            defaults.get(key).map(String::as_str).unwrap_or(key)
        } else {
            key
        };
        found.push(Dependency {
            name: name.to_string(),
            line: dependency_line(text, key, table_name),
            disables_default_features: value
                .get("default-features")
                .and_then(|default_features| default_features.as_bool())
                == Some(false),
            optional: value
                .get("optional")
                .and_then(|optional| optional.as_bool())
                == Some(true),
        });
    }
}

/// 表ごとに key の宣言行を探す。同じ key が別の表（target 別など）にもあるとき、
/// 違う行を診断に使わない。
fn dependency_line(text: &str, key: &str, table: &str) -> usize {
    let wanted = normalize(table);
    let mut sections = sections(text);
    sections.sort_by_key(|(name, _, _)| if normalize(name) == wanted { 0 } else { 1 });
    let suffix = table.rsplit('.').next().unwrap_or(table);
    for (name, start, end) in &sections {
        let same_table = normalize(name) == wanted;
        let same_suffix = name == suffix || name.ends_with(&format!(".{suffix}"));
        if !same_table && !same_suffix {
            continue;
        }
        for line in *start..=*end {
            if declares_key(text.lines().nth(line - 1).unwrap_or(""), key) {
                return line;
            }
        }
    }
    1
}

/// 表の一覧 `(名前, 本文の開始行, 終了行)`。行は 1 始まり。
fn sections(text: &str) -> Vec<(String, usize, usize)> {
    let mut sections: Vec<(String, usize, usize)> = Vec::new();
    let total = text.lines().count().max(1);
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        let Some(header) = trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        else {
            continue;
        };
        if let Some((_, _, end)) = sections.last_mut() {
            *end = index;
        }
        sections.push((header.to_string(), index + 2, total));
    }
    sections
}

fn normalize(table: &str) -> String {
    table.replace(['\'', '"'], "")
}

fn declares_key(line: &str, key: &str) -> bool {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix(key)
        .or_else(|| trimmed.strip_prefix(&format!("\"{key}\"")));
    let Some(rest) = rest else {
        return false;
    };
    let rest = rest.trim_start();
    rest.starts_with('=') || rest.starts_with('.')
}
