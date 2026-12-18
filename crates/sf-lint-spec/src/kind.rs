//! crate の種別（`[package.metadata.snowfairy] kind`）と、種別ごとの依存方向・標準モジュール。
//!
//! crate 名の一覧は持たない。種別は各 crate の `Cargo.toml` が宣言し、名前の接頭辞と
//! 合っているかを `common_crate_kind` が検査する。ルールはここの表だけを引く。

/// crate の種別。同じ側（host / app）の中では、下の層から上の層へだけ依存できる。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// 値・wire・拡張の公開契約。何にも依存しない。
    Contract,
    /// Host への接続と要求の管理。GPUI にも OS にも依存せず、host 側と app 側の両方が使う。
    Client,
    /// 縦に 1 crate の機能（terminal / editor / files / mcp）。
    Feature,
    HostRuntime,
    HostInfra,
    HostTransport,
    /// Host の組み立て。
    HostComposition,
    ExtensionWorker,
    AppCore,
    AppKit,
    AppShell,
    AppWorkbench,
    AppLauncher,
    /// クライアントの起動 entry（Desktop / Web）。
    AppEntry,
}

impl Kind {
    pub const ALL: &'static [Kind] = &[
        Kind::Contract,
        Kind::Client,
        Kind::Feature,
        Kind::HostRuntime,
        Kind::HostInfra,
        Kind::HostTransport,
        Kind::HostComposition,
        Kind::ExtensionWorker,
        Kind::AppCore,
        Kind::AppKit,
        Kind::AppShell,
        Kind::AppWorkbench,
        Kind::AppLauncher,
        Kind::AppEntry,
    ];

    /// `Cargo.toml` に書く名前。
    pub const fn name(self) -> &'static str {
        match self {
            Self::Contract => "contract",
            Self::Client => "client",
            Self::Feature => "feature",
            Self::HostRuntime => "host-runtime",
            Self::HostInfra => "host-infra",
            Self::HostTransport => "host-transport",
            Self::HostComposition => "host-composition",
            Self::ExtensionWorker => "extension-worker",
            Self::AppCore => "app-core",
            Self::AppKit => "app-kit",
            Self::AppShell => "app-shell",
            Self::AppWorkbench => "app-workbench",
            Self::AppLauncher => "app-launcher",
            Self::AppEntry => "app-entry",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|kind| kind.name() == text)
    }

    /// 宣言できる種別の一覧（help に出す）。
    pub fn names() -> String {
        Self::ALL
            .iter()
            .map(|kind| kind.name())
            .collect::<Vec<_>>()
            .join(" / ")
    }

    /// この種別の crate が依存してよい種別。自分自身は常に許す。
    pub const fn allowed_dependencies(self) -> &'static [Kind] {
        use Kind::*;
        match self {
            Contract => &[Contract],
            Client => &[Client, Contract],
            Feature => &[Feature, Contract, AppCore, HostInfra],
            HostRuntime => &[HostRuntime, Contract],
            HostInfra => &[HostInfra, HostRuntime, Contract],
            HostTransport => &[HostTransport, HostRuntime, Client, Contract],
            HostComposition => &[
                HostComposition,
                HostTransport,
                HostInfra,
                HostRuntime,
                ExtensionWorker,
                Feature,
                Client,
                Contract,
            ],
            ExtensionWorker => &[ExtensionWorker, Contract],
            AppCore => &[AppCore, Client, Contract],
            AppKit => &[AppKit, Contract],
            AppShell => &[AppShell, AppCore, AppKit, Client, Contract],
            AppWorkbench => &[
                AppWorkbench,
                AppShell,
                AppCore,
                AppKit,
                Feature,
                Client,
                Contract,
            ],
            AppLauncher => &[AppLauncher, Contract],
            AppEntry => &[
                AppEntry,
                AppLauncher,
                AppWorkbench,
                AppShell,
                AppCore,
                AppKit,
                Feature,
                HostComposition,
                HostInfra,
                HostRuntime,
                Client,
                Contract,
            ],
        }
    }

    /// crate 名の接頭辞とこの種別が両立するか。`sf-host*` は host 側、`sf-app*` は app 側、
    /// `sf-extension*` は extension 側か contract。接頭辞の無い名前は contract / client / feature /
    /// app-kit だけ。自己申告で緩い層を名乗れないようにする。
    pub fn accepts_crate_name(self, name: &str) -> bool {
        let side = if name.starts_with("sf-host") {
            Side::Host
        } else if name.starts_with("sf-app") {
            Side::App
        } else if name.starts_with("sf-extension") {
            Side::Extension
        } else {
            Side::None
        };
        match (side, self) {
            (
                Side::Host,
                Kind::HostRuntime | Kind::HostInfra | Kind::HostTransport | Kind::HostComposition,
            ) => true,
            (Side::App, kind) => kind.is_app(),
            (Side::Extension, Kind::ExtensionWorker | Kind::Contract) => true,
            (Side::None, Kind::Contract | Kind::Client | Kind::Feature | Kind::AppKit) => true,
            _ => false,
        }
    }

    const fn is_app(self) -> bool {
        matches!(
            self,
            Self::AppCore
                | Self::AppKit
                | Self::AppShell
                | Self::AppWorkbench
                | Self::AppLauncher
                | Self::AppEntry
        )
    }

    /// 画面を描画し得る種別。それ以外は GPUI への依存を禁じる。
    /// feature は描画しない。画面の Entity は app-workbench、部品は app-kit が持つ。
    pub const fn renders(self) -> bool {
        matches!(
            self,
            Self::AppKit | Self::AppShell | Self::AppWorkbench | Self::AppLauncher | Self::AppEntry
        )
    }

    /// 描画しない種別が GPUI を使おうとしたときの移し先。help にそのまま出す。描画する種別は `None`。
    pub const fn gpui_destination(self) -> Option<&'static str> {
        if self.renders() {
            return None;
        }
        Some(match self {
            Self::Feature => {
                "画面の Entity（Context の配線・入力やマウスの受け口）は app-workbench の `src/view/features/<機能>/` へ、描画の部品は app-kit へ移し、この crate には model / state / 宣言だけを残す"
            }
            Self::AppCore => {
                "GPUI との橋渡しは app-shell の view へ移し、この crate には GPUI を使わない状態と処理だけを残す"
            }
            _ => {
                "描画は app 側（画面は app-workbench、部品は app-kit）が受け持つ。この crate は contract の値だけを渡す"
            }
        })
    }

    /// 同名の公開型を module 単位で検査する種別。複数の crate を module へ統合した crate は、
    /// 統合前の crate 境界と同じ安全網を module 境界で保つ。
    pub const fn scopes_type_names_by_module(self) -> bool {
        matches!(
            self,
            Self::Contract | Self::Feature | Self::AppShell | Self::AppWorkbench
        )
    }

    /// 標準モジュールの形を強制する種別。値と wire だけを持つ契約以外のすべて。
    pub const fn enforces_module_shape(self) -> bool {
        !matches!(self, Self::Contract)
    }
}

enum Side {
    Host,
    App,
    Extension,
    None,
}

/// crate 内の標準モジュールと順位。順位の高いモジュールは、低いモジュールだけを参照できる。
/// 同じ順位の別モジュールは互いに参照できない。
pub const STANDARD_MODULES: &[(&str, u8)] = &[
    ("model", 0),
    ("port", 1),
    ("service", 2),
    ("adapter", 3),
    ("state", 3),
    ("view", 4),
    ("wiring", 5),
];

/// `src/` 直下に置いてよい標準モジュール以外のもの（crate の入口と Cargo の規約）。
pub const ROOT_ENTRIES: &[&str] = &["lib", "main", "bin", "tests", "test_support"];

/// 標準モジュールが直接触ってはいけないもの。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Purity {
    /// GPUI（描画ライブラリ）。
    pub gpui: bool,
    pub io: IoLevel,
}

/// 直接 I/O の禁止の強さ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IoLevel {
    /// 制約なし。
    Allowed,
    /// ファイル・プロセス・ネットワーク（`fs` / `net` / `process`）。`std::io` の型や trait は使える。
    Resources,
    /// `std::io` も含む。標準入出力を含め、描画スレッドで触れるものを全て禁じる。
    All,
}

/// 標準モジュールごとの禁止事項。表にない名前は制約なし。
pub fn module_purity(name: &str) -> Option<Purity> {
    let (gpui, io) = match name {
        "model" | "port" | "service" | "state" => (true, IoLevel::Resources),
        "adapter" => (true, IoLevel::Allowed),
        "view" => (false, IoLevel::All),
        _ => return None,
    };
    Some(Purity { gpui, io })
}

/// `Cargo.toml` の本文から `[package.metadata.snowfairy] kind` の値を取り出す。
/// 解析ライブラリを持たない nightly 側（sf-dylint）も同じ宣言を読めるようにする。
pub fn declared_kind_name(manifest: &str) -> Option<&str> {
    let mut inside = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[package.metadata.snowfairy]";
            continue;
        }
        if !inside {
            continue;
        }
        let (key, value) = line.split_once('=')?;
        if key.trim() == "kind" {
            return value.trim().trim_matches('"').split('"').next();
        }
    }
    None
}

pub fn module_rank(name: &str) -> Option<u8> {
    STANDARD_MODULES
        .iter()
        .find(|(module, _)| *module == name)
        .map(|(_, rank)| *rank)
}

/// 意味の無い分割・何でも入れの名前。責務の名前を付ける。
pub fn is_mechanical_name(stem: &str) -> bool {
    if matches!(
        stem,
        "rest" | "misc" | "helpers" | "helper" | "utils" | "util" | "etc" | "other"
    ) {
        return true;
    }
    stem.strip_prefix("part")
        .or_else(|| stem.rsplit_once("_part").map(|(_, tail)| tail))
        .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|byte| byte.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_names_round_trip() {
        for kind in Kind::ALL {
            assert_eq!(Kind::parse(kind.name()), Some(*kind));
        }
        assert_eq!(Kind::parse("host"), None);
    }

    #[test]
    fn crate_name_prefix_limits_the_declared_kind() {
        assert!(Kind::HostRuntime.accepts_crate_name("sf-host-runtime"));
        assert!(Kind::HostComposition.accepts_crate_name("sf-host"));
        assert!(!Kind::AppEntry.accepts_crate_name("sf-host-remote"));
        assert!(!Kind::Feature.accepts_crate_name("sf-host-extra"));
        assert!(Kind::AppShell.accepts_crate_name("sf-app-shell"));
        assert!(!Kind::HostInfra.accepts_crate_name("sf-app-shell"));
        assert!(Kind::Contract.accepts_crate_name("sf-extension-api"));
        assert!(Kind::ExtensionWorker.accepts_crate_name("sf-extension-worker"));
        assert!(Kind::Feature.accepts_crate_name("sf-terminal"));
        assert!(Kind::AppKit.accepts_crate_name("sf-ui-kit"));
        assert!(Kind::Client.accepts_crate_name("sf-client"));
        assert!(!Kind::Client.accepts_crate_name("sf-host-client"));
        assert!(!Kind::HostRuntime.accepts_crate_name("sf-terminal"));
    }

    #[test]
    fn every_kind_may_depend_on_itself_and_contract() {
        for kind in Kind::ALL {
            assert!(kind.allowed_dependencies().contains(kind), "{kind:?}");
            assert!(
                kind.allowed_dependencies().contains(&Kind::Contract),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn host_never_reaches_the_app_side() {
        let app = [
            Kind::AppCore,
            Kind::AppKit,
            Kind::AppShell,
            Kind::AppWorkbench,
        ];
        for kind in Kind::ALL
            .iter()
            .filter(|kind| kind.name().starts_with("host-"))
        {
            for target in app {
                assert!(!kind.allowed_dependencies().contains(&target), "{kind:?}");
            }
        }
        assert!(
            !Kind::AppWorkbench
                .allowed_dependencies()
                .contains(&Kind::HostComposition)
        );
    }

    #[test]
    fn mechanical_names_are_detected() {
        for name in [
            "part1",
            "part12",
            "rest",
            "misc",
            "helpers",
            "utils",
            "window_part3",
        ] {
            assert!(is_mechanical_name(name), "{name}");
        }
        for name in [
            "partition",
            "parts",
            "particle",
            "selection",
            "settings_page",
        ] {
            assert!(!is_mechanical_name(name), "{name}");
        }
    }

    #[test]
    fn declared_kind_is_read_from_the_metadata_table() {
        let text = "[package]\nname = \"x\"\n\n[package.metadata.snowfairy]\nkind = \"feature\"\n";
        assert_eq!(declared_kind_name(text), Some("feature"));
        assert_eq!(declared_kind_name("[package]\nname = \"x\"\n"), None);
        assert_eq!(declared_kind_name("[other]\nkind = \"feature\"\n"), None);
    }

    #[test]
    fn renders_matches_the_app_side_only() {
        assert!(!Kind::Feature.renders());
        assert!(Kind::AppKit.renders());
        assert!(Kind::AppWorkbench.renders());
        assert!(Kind::AppEntry.renders());
        assert!(!Kind::Contract.renders());
        assert!(!Kind::AppCore.renders());
        assert!(!Kind::HostComposition.renders());
    }

    #[test]
    fn every_non_rendering_kind_has_a_gpui_destination() {
        for kind in Kind::ALL {
            assert_eq!(
                kind.gpui_destination().is_some(),
                !kind.renders(),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn module_ranks_order_the_layers() {
        assert!(module_rank("model") < module_rank("service"));
        assert_eq!(module_rank("adapter"), module_rank("state"));
        assert_eq!(module_rank("components"), None);
    }
}
