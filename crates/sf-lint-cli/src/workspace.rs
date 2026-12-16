//! 検査対象の workspace を読み込む。
//!
//! `cargo metadata` は使わない。crate を移動している最中は manifest が壊れて
//! metadata 自体が落ちるため、検査したい対象（自分の manifest とソース）だけを
//! 直接読むほうが安定する。依存は `Cargo.toml` の table をそのまま解釈する。

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::{DirEntry, WalkDir};

use sf_lint_spec::kind::Kind;

use crate::manifest::{declared_kind, dependencies, workspace_defaults, workspace_members};

// 生成物・外部コード。深さに関係なく走査しない。
const ALWAYS_SKIPPED_DIRECTORIES: &[&str] = &[".git", "target", "vendor", "node_modules"];
// リポジトリ直下の管理ディレクトリ。構造の規則は走査せず、コード全体の規則だけが読む。
// crate 内の同名 module は構造の規則も走査する。
const ROOT_SKIPPED_DIRECTORIES: &[&str] = &["tools", "sites", "assets", "docs"];
/// コード全体の規則が読む拡張子。CSS・HTML・Markdown は散文のため対象外。
const CODE_EXTENSIONS: &[&str] = &["rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py"];

/// 1 つの Rust ソース。
pub struct SourceFile {
    relative: String,
    text: String,
    line_count: usize,
    // syn の解析は必要になったルールだけが要求する（行数・path 規則では不要）。
    syntax: OnceCell<Result<syn::File, String>>,
}

impl SourceFile {
    /// リポジトリルートからの `/` 区切り path。
    pub fn relative(&self) -> &str {
        &self.relative
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn line_count(&self) -> usize {
        self.line_count
    }

    /// 構文木。解析できなければ理由を返す。
    pub fn syntax(&self) -> Result<&syn::File, &str> {
        let cell = self
            .syntax
            .get_or_init(|| syn::parse_file(&self.text).map_err(|error| error.to_string()));
        match cell {
            Ok(file) => Ok(file),
            Err(error) => Err(error.as_str()),
        }
    }
}

/// manifest に書かれた 1 依存。
pub struct Dependency {
    /// 依存として参照する名前（`package = "..."` があればその名前）。
    pub name: String,
    /// manifest 上の行番号（1 始まり）。違反位置に使う。
    pub line: usize,
    /// `default-features = false` を書いているか。
    pub disables_default_features: bool,
    /// `optional = true` を書いているか（feature でのみ有効になる依存）。
    pub optional: bool,
}

/// 1 crate。
pub struct CrateInfo {
    /// `[package].name`。
    pub name: String,
    /// crate のディレクトリ（ルート直下なら空文字）。
    pub directory: String,
    /// manifest の path（ルートからの相対）。
    pub manifest_path: String,
    /// manifest 本文。違反行の特定に使う。
    pub manifest: String,
    /// 通常・開発・ビルド・target 別の全依存。
    pub dependencies: Vec<Dependency>,
    /// `[package.metadata.snowfairy] kind` の宣言。無ければ `None`。
    pub declared_kind: Option<DeclaredKind>,
}

/// manifest に書かれた種別の宣言。
pub struct DeclaredKind {
    pub value: String,
    /// manifest 上の行番号（1 始まり）。
    pub line: usize,
}

impl CrateInfo {
    /// 宣言が既知の種別のとき、その種別。
    pub fn kind(&self) -> Option<Kind> {
        self.declared_kind
            .as_ref()
            .and_then(|declared| Kind::parse(&declared.value))
    }

    pub fn depends_on(&self, name: &str) -> Option<&Dependency> {
        self.dependencies.iter().find(|dep| dep.name == name)
    }

    /// `directory` がこの crate の中にあるか。
    pub fn contains(&self, directory: &str) -> bool {
        self.directory.is_empty()
            || directory == self.directory
            || directory
                .strip_prefix(&self.directory)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// 検査対象全体。
pub struct SourceTree {
    root: PathBuf,
    files: Vec<SourceFile>,
    code_files: Vec<SourceFile>,
    directories: BTreeSet<String>,
    crates: Vec<CrateInfo>,
    packages: BTreeMap<String, String>,
    members: Vec<String>,
}

impl SourceTree {
    pub fn load(root: &Path) -> Result<Self, String> {
        let root = root
            .canonicalize()
            .map_err(|error| format!("{}: ルートを解決できない: {error}", root.display()))?;
        let mut workspace = Self {
            root,
            files: Vec::new(),
            code_files: Vec::new(),
            directories: BTreeSet::new(),
            crates: Vec::new(),
            packages: BTreeMap::new(),
            members: Vec::new(),
        };
        workspace.members = workspace_members(&workspace.root)?;
        let defaults = workspace_defaults(&workspace.root)?;
        let walker = WalkDir::new(&workspace.root)
            .into_iter()
            .filter_entry(is_relevant_entry);
        for entry in walker {
            let entry = entry.map_err(|error| error.to_string())?;
            let relative = workspace.relative(entry.path());
            let managed = in_managed_directory(&relative, entry.file_type().is_dir());
            if entry.file_type().is_dir() {
                if !managed {
                    workspace.directories.insert(relative);
                }
                continue;
            }
            let extension = entry.path().extension().and_then(|ext| ext.to_str());
            if entry.file_name() == "Cargo.toml" {
                workspace.push_package(entry.path())?;
                if !managed {
                    workspace.push_crate(entry.path(), &defaults)?;
                }
            } else if extension.is_some_and(|ext| CODE_EXTENSIONS.contains(&ext)) {
                let source = workspace.read_source(entry.path())?;
                if extension == Some("rs") && !managed {
                    workspace.files.push(workspace.read_source(entry.path())?);
                }
                workspace.code_files.push(source);
            }
        }
        workspace
            .code_files
            .sort_by(|left, right| left.relative.cmp(&right.relative));
        Ok(workspace)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn files(&self) -> &[SourceFile] {
        &self.files
    }

    /// リポジトリ内の全ディレクトリ（`/` 区切り、ルートは空文字）。
    pub fn directories(&self) -> &BTreeSet<String> {
        &self.directories
    }

    pub fn crates(&self) -> &[CrateInfo] {
        &self.crates
    }

    /// 管理ディレクトリを含むリポジトリ全体のコード（path 順）。
    pub fn code_files(&self) -> &[SourceFile] {
        &self.code_files
    }

    /// ルート workspace の member crate。`members` の指定が無ければ全 crate。
    pub fn member_crates(&self) -> impl Iterator<Item = &CrateInfo> {
        self.crates.iter().filter(|krate| {
            self.members.is_empty()
                || self
                    .members
                    .iter()
                    .any(|member| match member.strip_suffix("/*") {
                        Some(parent) => krate
                            .directory
                            .rsplit_once('/')
                            .is_some_and(|(directory, _)| directory == parent),
                        None => krate.directory == *member,
                    })
        })
    }

    /// `path` を含む crate。入れ子なら最も内側。
    pub fn crate_of(&self, path: &str) -> Option<&CrateInfo> {
        self.crates
            .iter()
            .filter(|krate| !krate.directory.is_empty() && krate.contains(path))
            .max_by_key(|krate| krate.directory.len())
    }

    /// `path` を含む crate の `(ディレクトリ, package 名)`。
    pub fn package_of(&self, path: &str) -> Option<(&str, &str)> {
        let mut directory = path;
        loop {
            directory = directory.rsplit_once('/').map_or("", |(parent, _)| parent);
            if let Some((directory, name)) = self.packages.get_key_value(directory) {
                return Some((directory.as_str(), name.as_str()));
            }
            if directory.is_empty() {
                return None;
            }
        }
    }

    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn read_source(&self, path: &Path) -> Result<SourceFile, String> {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("{}: 読めない: {error}", path.display()))?;
        let line_count = text.lines().count();
        Ok(SourceFile {
            relative: self.relative(path),
            text,
            line_count,
            syntax: OnceCell::new(),
        })
    }

    /// 走査対象外のディレクトリを含む全 crate の package 名。読めない manifest は
    /// ディレクトリ名で代用するため、ここでは失敗にしない。
    fn push_package(&mut self, path: &Path) -> Result<(), String> {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("{}: 読めない: {error}", path.display()))?;
        let name = text.parse::<toml::Table>().ok().and_then(|value| {
            value
                .get("package")?
                .get("name")?
                .as_str()
                .map(str::to_string)
        });
        if let Some(name) = name {
            let manifest = self.relative(path);
            let directory = manifest.strip_suffix("/Cargo.toml").unwrap_or("");
            self.packages.insert(directory.to_string(), name);
        }
        Ok(())
    }

    fn push_crate(
        &mut self,
        path: &Path,
        defaults: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let manifest = fs::read_to_string(path)
            .map_err(|error| format!("{}: 読めない: {error}", path.display()))?;
        let value: toml::Value = manifest
            .parse()
            .map_err(|error| format!("{}: TOML として壊れている: {error}", path.display()))?;
        // 「[package] を持つ Cargo.toml」だけを crate とみなす。workspace の
        // 仮想 manifest は package を持たないので自然に外れる。
        let Some(package) = value.get("package").and_then(|package| package.as_table()) else {
            return Ok(());
        };
        let Some(name) = package.get("name").and_then(|name| name.as_str()) else {
            return Err(format!("{}: [package].name が無い", path.display()));
        };
        let manifest_path = self.relative(path);
        let directory = manifest_path
            .strip_suffix("/Cargo.toml")
            .unwrap_or("")
            .to_string();
        self.crates.push(CrateInfo {
            name: name.to_string(),
            directory,
            manifest_path,
            dependencies: dependencies(&value, &manifest, defaults),
            declared_kind: declared_kind(&value, &manifest),
            manifest,
        });
        Ok(())
    }
}

/// 検査対象の entry か。生成物と外部コードを外す。
fn is_relevant_entry(entry: &DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return true;
    }
    let Some(name) = entry.file_name().to_str() else {
        return true;
    };
    !ALWAYS_SKIPPED_DIRECTORIES.contains(&name)
}

/// リポジトリ直下の管理ディレクトリの中（またはそのもの）か。
fn in_managed_directory(relative: &str, is_directory: bool) -> bool {
    let top = match relative.split_once('/') {
        Some((top, _)) => top,
        None if is_directory => relative,
        None => return false,
    };
    ROOT_SKIPPED_DIRECTORIES.contains(&top)
}
