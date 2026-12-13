//! 契約クレート（`sf-protocol`, `sf-extension-api`）から上位クレートへの依存禁止。

use sf_lint_spec::{CONTRACT_CRATES, CONTRACT_FORBIDDEN_DEPENDENCIES};

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule};

pub const ID: &str = "protocol_no_upstream";

pub struct ProtocolNoUpstream;

pub static RULE: ProtocolNoUpstream = ProtocolNoUpstream;

impl Rule for ProtocolNoUpstream {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for krate in context.workspace.crates() {
            if !krate
                .directory
                .strip_prefix("crates/")
                .is_some_and(|folder| CONTRACT_CRATES.contains(&folder))
            {
                continue;
            }
            for dependency in &krate.dependencies {
                if !CONTRACT_FORBIDDEN_DEPENDENCIES.contains(&dependency.name.as_str()) {
                    continue;
                }
                diagnostics.push(Diagnostic::new(
                    ID,
                    &krate.manifest_path,
                    dependency.line,
                    1,
                    format!(
                        "契約クレート `{}` が上位クレート `{}` に依存している",
                        krate.name, dependency.name
                    ),
                    "契約は最下層に置く。共有する型は `sf-protocol` へ、UI 部品は `sf-ui-kit` へ移す",
                ));
            }
        }
        diagnostics
    }
}
