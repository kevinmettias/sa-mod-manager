//! Package layouts the detector recognizes (loader mirrors, path-streaming nodes), reported as insights.

use super::{PackageReport, ReadmeInsight, build_readme_insight, ReadmeInsightKind, ReadmeInsightText, ReadmeInsightMeta, LANGUAGE_PACK_MAX_CONFIDENCE, Component, normalize_path, file_name};
use crate::capabilities::package_store::LayoutRuleSpec;

pub(in crate::planning::analysis) fn add_layout_insights(
    report: &PackageReport,
    rules: &[LayoutRuleSpec],
    insights: &mut Vec<ReadmeInsight>,
)
{
    for layout in detected_layout_templates(report, rules)
    {
        let insight = readme_insight!(
            ReadmeInsightKind::Layout,
            "layout template".to_string(),
            layout,
            ReadmeInsightMeta {
                source_readme: "package layout",
                line_number: 0,
                evidence: "",
                confidence: LANGUAGE_PACK_MAX_CONFIDENCE,
                rule_id: "layout.template",
            },
        );
        insights.push(insight);
    }
}

pub(in crate::planning::analysis) fn detected_layout_templates(
    report: &PackageReport,
    rules: &[LayoutRuleSpec],
) -> Vec<String>
{
    let component_keys: Vec<String> = report
        .component_paths
        .iter()
        .map(Component::key)
        .collect();
    let lower_paths: Vec<String> = report
        .entries
        .iter()
        .map(|entry| normalize_path(&entry.path).to_ascii_lowercase())
        .collect();
    let mut layouts = Vec::new();
    for rule in rules
    {
        let all_match = rule
            .all_components
            .iter()
            .all(|component| component_keys.iter().any(|key| key.eq_ignore_ascii_case(component)));
        let any_match = rule.any_components.is_empty()
            || rule
                .any_components
                .iter()
                .any(|component| component_keys.iter().any(|key| key.eq_ignore_ascii_case(component)));
        let folders_match = rule.path_folders.is_empty()
            || lower_paths.iter().any(|path| {
                rule.path_folders
                    .iter()
                    .any(|folder| path.contains(&format!("/{folder}/")))
            });
        let trigger_match = match rule.trigger.as_deref()
        {
            None => true,
            Some("streaming_nodes") =>
            {
                lower_paths
                    .iter()
                    .any(|path| is_streaming_nodes(path))
            }
            Some("player_img") =>
            {
                lower_paths.iter().any(|path| {
                    path.split('/')
                        .any(|segment| segment == "player.img" || segment == "player_img")
                })
            }
            Some(_) => false,
        };
        if all_match && any_match && folders_match && trigger_match
        {
            layouts.push(rule.text.clone());
        }
    }
    layouts.sort();
    layouts.dedup();
    return layouts;
}

/// A `nodes<N>.dat` path-streaming file (nodes0.dat … nodes63.dat), which
/// ModLoader's std.stream only loads from inside an `*.img` folder.
pub(in crate::planning::analysis) fn is_streaming_nodes(path: &str) -> bool
{
    let name = file_name(&path.to_ascii_lowercase()).to_string();
    let Some(stem) = name.strip_suffix(".dat") else
    {
        return false;
    };
    let Some(digits) = stem.strip_prefix("nodes") else
    {
        return false;
    };
    return !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit());
}
