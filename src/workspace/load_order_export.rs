use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::model::AppError;
use crate::prelude::log_info;
use crate::reporting::write_text_atomic;
use super::load_order::{plan_load_order, ConstraintReport};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct LootExportReport
{
    pub(crate) profile: String,
    pub(crate) path: String,
    /// Ordering rules written (one `after` edge each).
    pub(crate) rules: usize,
    /// Distinct plugin names carrying rules.
    pub(crate) plugins: usize,
}

/// Write the profile's derived ordering rules as a LOOT userlist, so a mature
/// tool can apply the catalog/metadata/readme findings. Edges imported *from* a
/// LOOT document are left out: echoing the user's own rules back would only
/// duplicate them. This is the inverse of `--import-loot`.
pub(crate) fn export_loot_userlist(
    game_root: &Path,
    profile_name: &str,
    path: &Path,
) -> Result<LootExportReport, AppError>
{
    let report = plan_load_order(game_root, profile_name)?;
    let document = render_loot_userlist(&report.constraints);
    let rules: usize = report
        .constraints
        .iter()
        .filter(|constraint| is_exportable_loot_edge(constraint))
        .count();
    let plugins = document.matches("  - name: ").count();
    write_text_atomic(path, &document)?;
    log_info!(
        "exported load-order rules of profile `{profile_name}` to {}",
        path.display()
    );
    return Ok(LootExportReport {
        profile: profile_name.to_string(),
        path: path.display().to_string(),
        rules,
        plugins,
    });
}

fn is_exportable_loot_edge(constraint: &ConstraintReport) -> bool
{
    return constraint.source != "loot"
        && !constraint.before.is_empty()
        && !constraint.after.is_empty()
        && constraint.before != constraint.after;
}

/// A LOOT userlist with one `plugins:` entry per rule subject. Single-quoted
/// scalars keep plugin names with spaces or colons unambiguous; a quote inside
/// a name is doubled, the YAML single-quoted escape.
fn render_loot_userlist(constraints: &[ConstraintReport]) -> String
{
    let mut after_by_subject: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for constraint in constraints.iter().filter(|constraint| is_exportable_loot_edge(constraint))
    {
        after_by_subject
            .entry(constraint.before.clone())
            .or_default()
            .insert(constraint.after.clone());
    }
    if after_by_subject.is_empty()
    {
        return "plugins: []\n".to_string();
    }
    let mut lines = vec!["plugins:".to_string()];
    for (subject, afters) in after_by_subject
    {
        lines.push(format!("  - name: {}", yaml_single_quoted(&subject)));
        lines.push("    after:".to_string());
        for after in afters
        {
            lines.push(format!("      - {}", yaml_single_quoted(&after)));
        }
    }
    return lines.join("\n") + "\n";
}

fn yaml_single_quoted(value: &str) -> String
{
    return format!("'{}'", value.replace('\'', "''"));
}

#[cfg(test)]
mod loot_export_tests
{
    use super::*;

    fn edge(before: &str, after: &str, source: &str) -> ConstraintReport
    {
        return ConstraintReport {
            id: format!("{before}->{after}"),
            before: before.to_string(),
            after: after.to_string(),
            source: source.to_string(),
            reason: String::new(),
            evidence: String::new(),
            status: "applied".to_string(),
        };
    }

    #[test]
    fn loot_userlist_renders_after_edges_and_skips_imported_rules()
    {
        let constraints = vec![
            edge("alpha", "beta", "catalog"),
            edge("alpha", "gamma", "metadata"),
            edge("alpha", "beta", "readme"),
            edge("delta", "epsilon", "loot"),
        ];
        assert_eq!(
            render_loot_userlist(&constraints),
            "plugins:\n  - name: 'alpha'\n    after:\n      - 'beta'\n      - 'gamma'\n",
            "one entry per subject, deduped, and LOOT-sourced edges are not echoed"
        );
    }

    #[test]
    fn loot_userlist_quotes_names_and_handles_no_rules()
    {
        assert_eq!(render_loot_userlist(&[]), "plugins: []\n");
        let constraints = vec![edge("Bob's Mod: HD", "Other Mod", "creators")];
        let document = render_loot_userlist(&constraints);
        assert!(document.contains("'Bob''s Mod: HD'"));
        assert!(document.contains("      - 'Other Mod'"));
    }
}
