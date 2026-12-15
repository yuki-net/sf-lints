//! crate 内の標準モジュールの参照方向。

use sf_lint_spec::kind::module_rank;
use syn::visit::{self, Visit};

use crate::Diagnostic;
use crate::rules::{CheckContext, Rule, util};

pub const ID: &str = "boundary_module_direction";

pub struct ModuleDirection;

pub static RULE: ModuleDirection = ModuleDirection;

impl Rule for ModuleDirection {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, context: &CheckContext<'_>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for krate in context.workspace.member_crates() {
            if !krate
                .kind()
                .is_some_and(|kind| kind.enforces_module_shape())
            {
                continue;
            }
            let prefix = format!("{}/src/", krate.directory);
            for file in context.workspace.files() {
                let Some(rest) = file.relative().strip_prefix(&prefix) else {
                    continue;
                };
                let top = rest.split('/').next().unwrap_or(rest);
                let own = top.strip_suffix(".rs").unwrap_or(top);
                let Some(own_rank) = module_rank(own) else {
                    continue;
                };
                let Some(syntax) = context.syntax(file) else {
                    continue;
                };
                let mut visitor = Collector::default();
                visitor.visit_file(syntax);
                for (used, line, column) in visitor.hits {
                    let Some(used_rank) = module_rank(&used) else {
                        continue;
                    };
                    if used == own || used_rank < own_rank {
                        continue;
                    }
                    diagnostics.push(Diagnostic::new(
                        ID,
                        file.relative(),
                        line,
                        column,
                        format!(
                            "`{own}` から `{used}` を参照している（{own} は {used} より下の層）"
                        ),
                        help(own, &used, own_rank),
                    ));
                }
            }
        }
        diagnostics
    }
}

fn help(own: &str, used: &str, own_rank: u8) -> String {
    let lower = lower_names(own_rank);
    if lower.is_empty() {
        return format!(
            "`{own}` はどの層も参照できない。参照している `{used}` 側の型を `{own}` へ移すか、値を引数で受け取る"
        );
    }
    format!(
        "共有する型は `{lower} / {own}` のいずれかへ移す。上の層の処理が必要なら port（trait）を介して注入する"
    )
}

fn lower_names(rank: u8) -> String {
    sf_lint_spec::kind::STANDARD_MODULES
        .iter()
        .filter(|(_, other)| *other < rank)
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(" / ")
}

/// `crate::<module>` の最初の segment を集める。
#[derive(Default)]
struct Collector {
    hits: Vec<(String, usize, usize)>,
}

impl Visit<'_> for Collector {
    fn visit_path(&mut self, node: &syn::Path) {
        record(
            &mut self.hits,
            node.segments
                .iter()
                .map(|s| (s.ident.to_string(), s.ident.span())),
        );
        visit::visit_path(self, node);
    }

    fn visit_use_tree(&mut self, node: &syn::UseTree) {
        for path in util::expand_use_tree(node) {
            record(&mut self.hits, path.into_iter());
        }
    }
}

fn record(
    hits: &mut Vec<(String, usize, usize)>,
    mut segments: impl Iterator<Item = (String, proc_macro2::Span)>,
) {
    if segments.next().is_none_or(|(first, _)| first != "crate") {
        return;
    }
    if let Some((second, span)) = segments.next() {
        let (line, column) = util::location(span);
        hits.push((second, line, column));
    }
}
