//! crate の種別（`[package.metadata.snowfairy] kind`）と、種別ごとの依存方向・標準モジュール。
//!
//! crate 名の一覧は持たない。種別は各 crate の `Cargo.toml` が宣言し、名前の接頭辞と
//! 合っているかを `common_crate_kind` が検査する。ルールはここの表だけを引く。

/// crate の種別。同じ側（host / app）の中では、下の層から上の層へだけ依存できる。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// 値・wire・拡張の公開契約。何にも依存しない。
    Contract,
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
            Feature => &[Feature, Contract, AppCore, AppKit, AppShell, HostInfra],
            HostRuntime => &[HostRuntime, Contract],
            HostInfra => &[HostInfra, HostRuntime, Contract],
            HostTransport => &[HostTransport, HostRuntime, Contract],
            HostComposition => &[
                HostComposition,
                HostTransport,
                HostInfra,
                HostRuntime,
                ExtensionWorker,
                Feature,
                Contract,
            ],
            ExtensionWorker => &[ExtensionWorker, Contract],
            AppCore => &[AppCore, Contract],
            AppKit => &[AppKit, Contract],
            AppShell => &[AppShell, AppCore, AppKit, Contract],
            AppWorkbench => &[AppWorkbench, AppShell, AppCore, AppKit, Feature, Contract],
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
                Contract,
            ],
        }
    }

    /// crate 名の接頭辞とこの種別が両立するか。`sf-host*` は host 側、`sf-app*` は app 側、
    /// `sf-extension*` は extension 側か contract。接頭辞の無い名前は contract / feature /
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
            (Side::None, Kind::Contract | Kind::Feature | Kind::AppKit) => true,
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

    /// 標準モジュールの形を強制する種別。適用する側は表を広げて増やす（例外リストは持たない）。
    pub const fn enforces_module_shape(self) -> bool {
        matches!(self, Self::Feature)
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
    fn module_ranks_order_the_layers() {
        assert!(module_rank("model") < module_rank("service"));
        assert_eq!(module_rank("adapter"), module_rank("state"));
        assert_eq!(module_rank("components"), None);
    }
}
