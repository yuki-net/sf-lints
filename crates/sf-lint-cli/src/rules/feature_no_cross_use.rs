//! ビルトイン機能クレート同士の直接参照禁止。

use sf_lint_spec::kind::Kind;

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, util};

pub const ID: &str = "feature_no_cross_use";

pub struct FeatureNoCrossUse;

pub static RULE: FeatureNoCrossUse = FeatureNoCrossUse;

impl Rule for FeatureNoCrossUse {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        let features = context
            .workspace
            .member_crates()
            .filter(|krate| krate.kind() == Some(Kind::Feature))
            .collect::<Vec<_>>();
        for krate in &features {
            let name = krate.name.as_str();
            let directory = &krate.directory;
            let siblings = features
                .iter()
                .map(|other| other.name.as_str())
                .filter(|other| *other != name)
                .collect::<Vec<_>>();
            let sibling_idents = siblings
                .iter()
                .map(|other| other.replace('-', "_"))
                .collect::<Vec<_>>();
            {
                for dependency in &krate.dependencies {
                    if siblings.contains(&dependency.name.as_str()) {
                        diagnostics.push(Diagnostic::new(
                            ID,
                            &krate.manifest_path,
                            dependency.line,
                            1,
                            format!(
                                "機能クレート `{name}` が別の機能クレート `{}` に依存している",
                                dependency.name
                            ),
                            "機能間の連携は contract 種別の crate のイベント・型を経由する",
                        ));
                    }
                }
            }
            for file in context.workspace.files() {
                if !util::under(file.relative(), directory) {
                    continue;
                }
                let Some(syntax) = context.syntax(file) else {
                    continue;
                };
                let mut matcher = util::Matcher::new(|parts: &[(String, proc_macro2::Span)]| {
                    sibling_idents.iter().any(|ident| parts[0].0 == *ident)
                });
                matcher.scan(syntax);
                for (path, line, column) in util::unique_lines(matcher.hits) {
                    diagnostics.push(Diagnostic::new(
                        ID,
                        file.relative(),
                        line,
                        column,
                        format!(
                            "機能クレート `{name}` が別の機能クレートの `{path}` を直接使っている"
                        ),
                        "機能間の連携は contract 種別の crate のイベント・型を経由する",
                    ));
                }
            }
        }
        diagnostics
    }
}
