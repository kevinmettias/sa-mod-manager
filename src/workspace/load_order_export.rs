// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::model::AppError;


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
pub(crate)     use crate::prelude::log_info;
pub(crate)     use crate::reporting::write_text_atomic;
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

/// A LOOT userlist with one `plugins:` entry per rule subject. `name: X,
/// after: [Y]` means X loads after Y, as `--import-loot` reads it, so each
/// edge is keyed by the plugin that loads later. Single-quoted scalars keep
/// plugin names with spaces or colons unambiguous; a quote inside a name is
/// doubled, the YAML single-quoted escape.
fn render_loot_userlist(constraints: &[ConstraintReport]) -> String
{
    let mut after_by_subject: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for constraint in constraints.iter().filter(|constraint| is_exportable_loot_edge(constraint))
    {
        after_by_subject
            .entry(constraint.after.clone())
            .or_default()
            .insert(constraint.before.clone());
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

fn is_exportable_loot_edge(constraint: &ConstraintReport) -> bool
{
    return constraint.source != "loot"
        && !constraint.before.is_empty()
        && !constraint.after.is_empty()
        && constraint.before != constraint.after;
}

#[cfg(test)]
mod loot_export_tests
{
    use super::*;

    #[test]
    fn loot_userlist_renders_after_edges_and_skips_imported_rules()
    {
        let constraints = vec![
            constraint_edge("alpha", "beta", "catalog"),
            constraint_edge("alpha", "gamma", "metadata"),
            constraint_edge("alpha", "beta", "readme"),
            constraint_edge("delta", "epsilon", "loot"),
        ];
        assert_eq!(
            render_loot_userlist(&constraints),
            "plugins:\n  - name: 'beta'\n    after:\n      - 'alpha'\n  - name: 'gamma'\n    after:\n      - 'alpha'\n",
            "one entry per later plugin, deduped, and LOOT-sourced edges are not echoed"
        );
    }

    #[test]
    fn an_exported_rule_reads_back_in_the_same_order()
    {
        // `name: X, after: [Y]` tells LOOT (and `--import-loot`) that X loads
        // after Y. The export wrote the plugin that loads first as the name,
        // so every rule came back reversed and a re-import contradicted the
        // rule it came from.
        let document = render_loot_userlist(&[constraint_edge("alpha", "beta", "catalog")]);

        let rules = crate::prelude::parse_loot_rules(&document);

        let [rule] = rules.plugins.as_slice() else
        {
            panic!("expected one rule, got {}: {document}", rules.plugins.len());
        };
        assert_eq!(rule.name, "beta", "the later plugin names the rule");
        assert_eq!(rule.after, vec!["alpha".to_string()], "after the earlier one");
    }

    fn constraint_edge(before: &str, after: &str, source: &str) -> ConstraintReport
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
    fn loot_userlist_quotes_names_and_handles_no_rules()
    {
        assert_eq!(render_loot_userlist(&[]), "plugins: []\n");
        let constraints = vec![constraint_edge("Bob's Mod: HD", "Other Mod", "creators")];
        let document = render_loot_userlist(&constraints);
        assert!(document.contains("  - name: 'Other Mod'"));
        assert!(document.contains("      - 'Bob''s Mod: HD'"));
    }
}
