//! Readme insights about instructions, option sets, rule packs, dry runs and saved overrides, and how one is built.

use super::{PackageReport, add_readme_choice_insights, add_layout_insights, add_language_insights, ReadmeInsight, ReadmeAction, ReadmeInsightKind};

pub(in crate::planning::analysis) const SAVED_OVERRIDE_CONFIDENCE: f32 = 0.80;

pub(in crate::planning::analysis) const BASIC_COPY_PROPOSAL_CONFIDENCE: f32 = 0.78;

pub(in crate::planning::analysis) const STRONG_COPY_PROPOSAL_CONFIDENCE: f32 = 0.90;

pub(in crate::planning::analysis) fn collect_readme_insights(
    report: &mut PackageReport,
    game_context: &crate::game::GameContext,
)
{
    let mut insights = Vec::new();
    add_instruction_insights(report, &mut insights);
    add_option_set_insights(report, &mut insights);
    add_readme_choice_insights(report, &mut insights);
    let layout_rules = game_context
        .readme_spec()
        .map(|spec| spec.layouts.as_slice())
        .unwrap_or(&[]);
    add_layout_insights(report, layout_rules, &mut insights);
    add_rule_pack_insights(report, &mut insights);
    add_dry_run_insights(report, &mut insights);
    add_override_insights(report, &mut insights);
    add_language_insights(report, &mut insights);
    report.readme_insights = insights;
}

pub(in crate::planning::analysis) fn add_instruction_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for instruction in &report.readme_instructions
    {
        let kind = match instruction.action {
            ReadmeAction::Copy => ReadmeInsightKind::Recipe,
            ReadmeAction::Requires => ReadmeInsightKind::Dependency,
            ReadmeAction::Conflict | ReadmeAction::DoNotInstall => ReadmeInsightKind::Conflict,
            ReadmeAction::Optional | ReadmeAction::ConditionalCopy => ReadmeInsightKind::OptionSet,
            ReadmeAction::LoadAfter | ReadmeAction::LoadBefore => ReadmeInsightKind::Conflict,
        };
        let source = instruction.source.as_deref().unwrap_or("unknown source");
        let target = instruction.target.as_deref().unwrap_or("unknown target");
        let detail = match instruction.action {
            ReadmeAction::Copy => format!("recipe step: copy {source} to {target}"),
            ReadmeAction::Requires => format!("dependency requirement: {target}"),
            ReadmeAction::Optional | ReadmeAction::ConditionalCopy => format!("optional or conditional source: {source} -> {target}"),
            ReadmeAction::Conflict => "compatibility warning from readme".to_string(),
            ReadmeAction::LoadAfter | ReadmeAction::LoadBefore => {
                "load-order or priority warning from readme".to_string()
            }
            ReadmeAction::DoNotInstall => "explicit do-not-install warning".to_string(),
        };
        let insight = readme_insight!(
            kind,
            instruction.action.to_string(),
            detail,
            ReadmeInsightMeta {
                source_readme: &instruction.source_readme,
                line_number: instruction.line_number,
                evidence: &instruction.text,
                confidence: instruction.confidence,
                rule_id: &format!("readme.{}", instruction.action),
            },
        );
        insights.push(insight);
    }
}

pub(in crate::planning::analysis) fn add_option_set_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for option in &report.option_groups
    {
        let insight = readme_insight!(
            ReadmeInsightKind::OptionSet,
            "package option".to_string(),
            format!("detected optional or mutually exclusive package folder: {option}"),
            ReadmeInsightMeta {
                source_readme: "package layout",
                line_number: 0,
                evidence: option,
                confidence: BASIC_COPY_PROPOSAL_CONFIDENCE,
                rule_id: "layout.option-folder",
            },
        );
        insights.push(insight);
    }
}

pub(in crate::planning::analysis) fn add_rule_pack_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    if !report.readme_instructions.is_empty()
    {
        let insight = readme_insight!(
            ReadmeInsightKind::Rule,
            "deterministic parser rules".to_string(),
            "used command verbs, fuzzy install-root targets, package contents, and confidence thresholds"
                .to_string(),
            ReadmeInsightMeta {
                source_readme: "parser rules",
                line_number: 0,
                evidence: "rules are local and human-editable in source/config-ready tables",
                confidence: STRONG_COPY_PROPOSAL_CONFIDENCE,
                rule_id: "rules.deterministic-readme-v1",
            },
        );
        insights.push(insight);
    }
}

pub(in crate::planning::analysis) fn add_dry_run_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for instruction in &report.readme_instructions
    {
        if !matches!(instruction.action, ReadmeAction::Copy)
        {
            continue;
        }
        let source = instruction.source.as_deref().unwrap_or("unknown source");
        let target = instruction.target.as_deref().unwrap_or("unknown target");
        let state = if instruction.confidence >= crate::settings::readme_auto_confidence() {
            "will auto-propose"
        } else if instruction.confidence >= crate::settings::readme_review_confidence() {
            "needs review before use"
        } else {
            "warning only"
        };
        let insight = readme_insight!(
            ReadmeInsightKind::DryRun,
            "install preview".to_string(),
            format!(
                "{state}: {source} -> {target}{}",
                crate::planning::readme_prose::review_reason_note(
                    &instruction.confidence_reasons,
                    if state == "will auto-propose"
                    {
                        crate::planning::readme_prose::ReviewNote::AutoProposed
                    }
                    else
                    {
                        crate::planning::readme_prose::ReviewNote::NeedsReview
                    },
                )
            ),
            ReadmeInsightMeta {
                source_readme: &instruction.source_readme,
                line_number: instruction.line_number,
                evidence: &instruction.text,
                confidence: instruction.confidence,
                rule_id: "dry-run.readme-copy",
            },
        );
        insights.push(insight);
    }
}

pub(in crate::planning::analysis) fn add_override_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    let needs_override = report.readme_instructions.iter().any(|instruction| {
        matches!(instruction.action, ReadmeAction::Copy)
            && (instruction.confidence < crate::settings::readme_auto_confidence()
                || instruction.source.is_none()
                || instruction.target.is_none())
    });
    if needs_override || !report.option_groups.is_empty()
    {
        let insight = readme_insight!(             ReadmeInsightKind::Override,             "saved override recommended".to_string(),             "user decisions for ambiguous sources, targets, or options should be saved in mod.json install roots/options"                 .to_string(),             ReadmeInsightMeta {                 source_readme: "parser policy",                 line_number: 0,                 evidence: "",                 confidence: SAVED_OVERRIDE_CONFIDENCE,                 rule_id: "override.user-decision",             },         );
        insights.push(insight);
    }
}

pub(in crate::planning::analysis) struct ReadmeInsightText
{
    pub(in crate::planning::analysis) title: String,
    pub(in crate::planning::analysis) detail: String,
}

pub(in crate::planning::analysis) struct ReadmeInsightMeta<'a>
{
    pub(in crate::planning::analysis) source_readme: &'a str,
    pub(in crate::planning::analysis) line_number: usize,
    pub(in crate::planning::analysis) evidence: &'a str,
    pub(in crate::planning::analysis) confidence: f32,
    pub(in crate::planning::analysis) rule_id: &'a str,
}

pub(in crate::planning::analysis) fn build_readme_insight(
    kind: ReadmeInsightKind,
    text: ReadmeInsightText,
    meta: ReadmeInsightMeta<'_>,
) -> ReadmeInsight
{
    return ReadmeInsight {
        kind,
        title: text.title,
        detail: text.detail,
        source_readme: meta.source_readme.to_string(),
        line_number: meta.line_number,
        evidence: meta.evidence.to_string(),
        confidence: meta.confidence,
        rule_id: meta.rule_id.to_string(),
    };
}
