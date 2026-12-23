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
        let segment_match = rule.any_segment_names.is_empty()
            || lower_paths.iter().any(|path| {
                path.split('/').any(|segment| {
                    rule.any_segment_names
                        .iter()
                        .any(|name| segment.eq_ignore_ascii_case(name))
                })
            });
        let has_file_selector = rule.file_prefix.is_some() || rule.file_suffix.is_some();
        let file_match = !has_file_selector
            || lower_paths.iter().any(|path| {
                layout_file_name_matches(
                    path,
                    rule.file_prefix.as_deref(),
                    rule.file_suffix.as_deref(),
                    rule.numeric_rest_after_prefix,
                )
            });
        if all_match && any_match && folders_match && segment_match && file_match
        {
            layouts.push(rule.text.clone());
        }
    }
    layouts.sort();
    layouts.dedup();
    return layouts;
}

/// Whether a lowercased path's file name matches the declared prefix, suffix
/// and optional all-digit rest between them.
pub(in crate::planning::analysis) fn layout_file_name_matches(
    path: &str,
    prefix: Option<&str>,
    suffix: Option<&str>,
    numeric_rest: bool,
) -> bool
{
    let name = file_name(&path.to_ascii_lowercase()).to_string();
    let Some(after_prefix) = prefix.map_or(Some(name.as_str()), |prefix| name.strip_prefix(prefix)) else
    {
        return false;
    };
    let Some(rest) = suffix.map_or(Some(after_prefix), |suffix| after_prefix.strip_suffix(suffix)) else
    {
        return false;
    };
    if numeric_rest
    {
        return !rest.is_empty()
            && rest.chars().all(|character| character.is_ascii_digit());
    }
    return true;
}
