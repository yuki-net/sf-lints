//! Snowfairy の crate の役割定義。
//!
//! 各ルールは対象 crate をここから判定し、対象外の crate は読み飛ばす。ルールごとに
//! crate 名の一覧を持たないので、crate を足すときに直すのはこのファイルだけになる。

pub mod kind;

/// crate の役割（依存方向の層）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// アプリ共通の値・規則・port と拡張の公開契約。
    Models,
    /// 拡張の契約。その拡張を使う層だけが参照できる。
    ExtensionContract,
    /// transport の契約。
    Protocol,
    Application,
    Runtime,
    /// 拡張の実行と OS に触れる実装。
    Infrastructure,
    /// 認証・wire・ページ配信。
    Transport,
    /// Host の組み立て。
    Host,
    /// 機能の画面。
    Ui,
    /// Client が持つ状態。
    ClientState,
    DesktopPersistence,
    DesktopEntry,
    DesktopLauncher,
    /// 外部拡張の Client 実装の組み立て。
    SfAppExtensions,
    WebEntry,
    SfClient,
    /// 共通の表示部品。
    UiKit,
    /// Window / Panel / Tab などの画面の枠組み。
    SfWorkspace,
}

impl Role {
    /// 出力と文書で使う層の名前。
    pub const fn name(self) -> &'static str {
        match self {
            Self::Models => "models",
            Self::ExtensionContract => "extension_contract",
            Self::Protocol => "protocol",
            Self::Application => "application",
            Self::Runtime => "runtime",
            Self::Infrastructure => "infrastructure",
            Self::Transport => "transport",
            Self::Host => "host",
            Self::Ui => "ui",
            Self::ClientState => "client_state",
            Self::DesktopPersistence => "desktop_persistence",
            Self::DesktopEntry => "desktop_entry",
            Self::DesktopLauncher => "desktop_launcher",
            Self::SfAppExtensions => "sf_app_extensions",
            Self::WebEntry => "web_entry",
            Self::SfClient => "sf_client",
            Self::UiKit => "ui_kit",
            Self::SfWorkspace => "sf_workspace",
        }
    }

    /// この役割の crate が依存してよい役割。
    pub const fn allowed_dependencies(self) -> &'static [Role] {
        use Role::*;
        match self {
            Models => &[Models],
            // 拡張の契約は、その拡張を使う層（Host 実装・Client 状態・UI）だけが参照できる。
            ExtensionContract => &[ExtensionContract, Models],
            Protocol => &[Protocol, Models],
            Application => &[Application, Models],
            Runtime => &[Runtime, Application, Models, Protocol],
            Infrastructure => &[
                Infrastructure,
                Application,
                Runtime,
                Models,
                ExtensionContract,
            ],
            Transport => &[Transport, Runtime, Protocol, Models, SfClient],
            Host => &[
                Host,
                Runtime,
                Application,
                Infrastructure,
                Transport,
                Models,
                Protocol,
            ],
            Ui => &[
                Ui,
                SfWorkspace,
                UiKit,
                ClientState,
                SfClient,
                Models,
                Protocol,
                ExtensionContract,
            ],
            ClientState => &[
                ClientState,
                SfWorkspace,
                Models,
                Protocol,
                SfClient,
                ExtensionContract,
            ],
            DesktopPersistence => &[
                DesktopPersistence,
                ClientState,
                SfClient,
                SfWorkspace,
                Models,
            ],
            DesktopEntry => &[
                DesktopEntry,
                SfAppExtensions,
                Ui,
                ClientState,
                SfClient,
                SfWorkspace,
                UiKit,
                DesktopPersistence,
                DesktopLauncher,
                Host,
                Runtime,
                Application,
                Infrastructure,
                Transport,
                Models,
                Protocol,
                ExtensionContract,
            ],
            DesktopLauncher => &[DesktopLauncher],
            // 外部拡張の Client 実装の組み立て。Host の実装や wire 契約へは依存しない。
            SfAppExtensions => &[
                SfAppExtensions,
                Ui,
                ClientState,
                SfClient,
                SfWorkspace,
                UiKit,
                Models,
                Protocol,
                ExtensionContract,
            ],
            WebEntry => &[
                WebEntry,
                SfAppExtensions,
                Ui,
                DesktopEntry,
                ClientState,
                SfWorkspace,
                Models,
                Protocol,
                SfClient,
                ExtensionContract,
            ],
            // GPUI 非依存の Client 基盤。`ClientState` を許可している層は同じ理由で参照できる。
            SfClient => &[SfClient, Models, Protocol],
            UiKit => &[UiKit, Models, Protocol],
            SfWorkspace => &[
                SfWorkspace,
                UiKit,
                ClientState,
                SfClient,
                Models,
                Protocol,
                ExtensionContract,
            ],
        }
    }

    /// この役割の crate が画面を描画し得るか。GPUI への依存を禁じる層は `false`。
    pub const fn can_render(self) -> bool {
        matches!(
            self,
            Self::Ui
                | Self::UiKit
                | Self::SfWorkspace
                | Self::DesktopEntry
                | Self::DesktopLauncher
                | Self::SfAppExtensions
                | Self::WebEntry
        )
    }
}

/// `crates/<名前>` の役割。ディレクトリ名がそのまま package 名になる。
pub const CRATES: &[(&str, Role)] = &[
    ("sf-app", Role::DesktopEntry),
    ("sf-app-core", Role::SfClient),
    ("sf-app-desktop", Role::DesktopEntry),
    ("sf-app-extensions", Role::SfAppExtensions),
    ("sf-app-launcher", Role::DesktopLauncher),
    ("sf-app-persistence", Role::DesktopPersistence),
    ("sf-app-shell", Role::SfWorkspace),
    ("sf-app-ui-kit", Role::UiKit),
    ("sf-app-web", Role::WebEntry),
    ("sf-app-web-wasm", Role::WebEntry),
    ("sf-app-workbench", Role::DesktopEntry),
    ("sf-client", Role::SfClient),
    ("sf-editor", Role::Ui),
    ("sf-extension-api", Role::Models),
    ("sf-extension-worker", Role::Infrastructure),
    ("sf-files", Role::Ui),
    ("sf-host", Role::Host),
    ("sf-host-extension-runtime", Role::Infrastructure),
    ("sf-host-extensions", Role::Infrastructure),
    ("sf-host-extensions-entry", Role::Infrastructure),
    ("sf-host-local-process", Role::Infrastructure),
    ("sf-host-local-terminal", Role::Infrastructure),
    ("sf-host-platform", Role::Infrastructure),
    ("sf-host-remote", Role::Transport),
    ("sf-host-runtime", Role::Runtime),
    ("sf-host-web", Role::Transport),
    ("sf-launcher", Role::DesktopLauncher),
    ("sf-mcp", Role::Runtime),
    ("sf-protocol", Role::Models),
    ("sf-terminal", Role::Ui),
    ("sf-ui-kit", Role::UiKit),
    ("sf-web-server", Role::Transport),
    ("sf-workspace", Role::SfWorkspace),
];

/// `external-extensions/<機能>-<役割>` の役割接尾辞。未登録の接尾辞は役割を持たない。
pub const EXTENSION_ROLES: &[(&str, Role)] = &[
    ("contract", Role::ExtensionContract),
    ("renderer", Role::Models),
    ("portable-renderer", Role::Models),
    ("logic", Role::Runtime),
    ("host", Role::Runtime),
    ("adapter", Role::Infrastructure),
    ("native", Role::Infrastructure),
    ("ui", Role::Ui),
    ("state", Role::ClientState),
];

/// 互いに直接参照してはいけないビルトイン機能 crate。
pub const FEATURE_CRATES: &[&str] = &["sf-editor", "sf-files", "sf-terminal"];

/// Host 側の crate。機能 crate へは `default-features = false` で依存する。
/// client 側の feature を引いて GPUI を Host へ持ち込まないための条件。
pub const HOST_CRATES: &[&str] = &["sf-host", "sf-host-extensions", "sf-host-local-terminal"];

/// 上位の crate に依存してはいけない契約 crate。
pub const CONTRACT_CRATES: &[&str] = &["sf-extension-api", "sf-protocol"];

/// 層の許可だけでは表せない、参照してよい module を限定した依存。
/// launcher は Desktop と同じ表示名・保存先を使うため `app_identity` だけを参照する。
pub const MODULE_LIMITED_DEPENDENCIES: &[(&str, &str, &str)] =
    &[("sf-app-launcher", "sf-protocol", "app_identity")];

/// 複数の crate を module へ統合した crate。同名の公開型を module 単位で検査し、
/// 統合前の crate 境界と同じ安全網を保つ。
pub const MODULE_SCOPED_CRATES: &[&str] = &[
    "sf-app",
    "sf-editor",
    "sf-files",
    "sf-protocol",
    "sf-terminal",
    "sf-workspace",
];

/// 表示言語データを持たない共通型の crate。文言の所有者は `sf-ui-kit`。
pub const COMMON_TYPE_CRATE: &str = "sf-protocol";

/// 契約 crate が依存してはいけない上位の package。
pub const CONTRACT_FORBIDDEN_DEPENDENCIES: &[&str] = &[
    "sf-app",
    "sf-client",
    "sf-editor",
    "sf-files",
    "sf-host",
    "sf-mcp",
    "sf-terminal",
    "sf-ui-kit",
    "sf-workspace",
    "gpui",
];

/// リポジトリルートからの crate ディレクトリ（`crates/sf-editor` など）の役割。
/// 未登録なら `None`。暗黙の既定の役割には倒さない。
pub fn role_of_directory(directory: &str) -> Option<Role> {
    let (area, folder) = directory.split_once('/')?;
    if folder.contains('/') {
        return None;
    }
    match area {
        "crates" => lookup(folder),
        "external-extensions" => extension_role(folder),
        _ => None,
    }
}

/// package 名または Rust の crate 名（`sf_editor`）の役割。
/// 外部拡張の package は `ext-<機能>-<役割>` と命名されている。
pub fn role_of_crate(name: &str) -> Option<Role> {
    let name = name.replace('_', "-");
    match name.strip_prefix("ext-") {
        Some(extension) => extension_role(extension),
        None => lookup(&name),
    }
}

fn lookup(name: &str) -> Option<Role> {
    CRATES
        .iter()
        .find(|(krate, _)| *krate == name)
        .map(|(_, role)| *role)
}

fn extension_role(folder: &str) -> Option<Role> {
    EXTENSION_ROLES
        .iter()
        .find(|(suffix, _)| {
            folder
                .strip_suffix(suffix)
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('-'))
        })
        .map(|(_, role)| *role)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_roles_cover_crates_and_extensions() {
        assert_eq!(role_of_directory("crates/sf-editor"), Some(Role::Ui));
        assert_eq!(
            role_of_directory("external-extensions/git-state"),
            Some(Role::ClientState)
        );
        assert_eq!(role_of_directory("external-extensions/git-mystery"), None);
        assert_eq!(role_of_directory("crates/sf-unknown"), None);
        assert_eq!(role_of_directory("features/sf-editor"), None);
        assert_eq!(role_of_directory("crates/sf-protocol/example"), None);
    }

    #[test]
    fn crate_names_accept_both_separators() {
        assert_eq!(role_of_crate("sf_host_web"), Some(Role::Transport));
        assert_eq!(role_of_crate("ext-git-ui"), Some(Role::Ui));
        assert_eq!(
            role_of_crate("ext_git_contract"),
            Some(Role::ExtensionContract)
        );
        assert_eq!(role_of_crate("raw_method"), None);
    }

    #[test]
    fn feature_and_contract_crates_are_registered() {
        for name in FEATURE_CRATES {
            assert_eq!(role_of_crate(name), Some(Role::Ui), "{name}");
        }
        for name in CONTRACT_CRATES {
            assert_eq!(role_of_crate(name), Some(Role::Models), "{name}");
        }
    }

    #[test]
    fn renamed_crates_keep_the_layer_of_their_old_name() {
        // 移行中は旧名と新名が併存する。層がずれると依存方向の検査が通らなくなる。
        for (new, old) in [
            ("sf-extension-worker", "sf-host-extension-runtime"),
            ("sf-host-extensions", "sf-host-extensions-entry"),
            ("sf-app-core", "sf-client"),
            ("sf-app-shell", "sf-workspace"),
            ("sf-app-workbench", "sf-app"),
            ("sf-app-desktop", "sf-app"),
            ("sf-app-web", "sf-app-web-wasm"),
            ("sf-app-ui-kit", "sf-ui-kit"),
            ("sf-launcher", "sf-app-launcher"),
            ("sf-web-server", "sf-host-web"),
        ] {
            assert!(role_of_crate(new).is_some(), "{new}");
            assert_eq!(role_of_crate(new), role_of_crate(old), "{new} / {old}");
        }
    }

    #[test]
    fn host_crates_are_registered_and_not_features() {
        for name in HOST_CRATES {
            assert!(role_of_crate(name).is_some(), "{name}");
            assert!(!FEATURE_CRATES.contains(name), "{name}");
        }
    }

    #[test]
    fn client_layers_can_reference_the_client_foundation() {
        // `sf-app-core`（SfClient）は GPUI 非依存の Client 基盤。シェルから `client_state` を
        // 出したため、画面・永続化・組み立ての層は `sf-app-shell` 経由ではなく直接参照する。
        for role in [
            Role::Ui,
            Role::DesktopPersistence,
            Role::DesktopEntry,
            Role::SfAppExtensions,
            Role::SfWorkspace,
            Role::WebEntry,
        ] {
            assert!(
                role.allowed_dependencies().contains(&Role::SfClient),
                "{role:?}"
            );
        }
        // Host と共通型は Client 基盤へ依存しない。
        assert!(!Role::Host.allowed_dependencies().contains(&Role::SfClient));
        assert!(
            !Role::Models
                .allowed_dependencies()
                .contains(&Role::SfClient)
        );
    }

    #[test]
    fn only_client_layers_render() {
        assert!(Role::Ui.can_render());
        assert!(Role::DesktopEntry.can_render());
        assert!(!Role::Host.can_render());
        assert!(!Role::ClientState.can_render());
    }
}
