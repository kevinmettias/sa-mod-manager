
/// A readme often lists the package's payloads as a table with a description
/// per file (`A.oiv => Full Mod`, `B.oiv => Only Sound Version`). Two described
/// files of the same kind in one folder, where the descriptions name a choice,
/// are alternatives the readme has already made explicit — surface that as an
/// option-set insight so the user picks one even though no folder rule sees it.
fn add_readme_choice_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    let mut rows: Vec<ReadmeChoiceRow> = Vec::new();
    for document in &report.readme_documents
    {
        for (index, raw) in document.text.lines().enumerate()
        {
            let Some(row) = parse_choice_row(raw) else {
                continue;
            };
            let Some(path) = match_entry_by_name(report, &row.name) else {
                continue;
            };
            rows.push(ReadmeChoiceRow {
                path,
                name: row.name,
                description: row.description,
                readme: document.path.clone(),
                line: index + 1,
                evidence: raw.trim().to_string(),
            });
        }
    }
    let mut groups: BTreeMap<(String, String), Vec<&ReadmeChoiceRow>> = BTreeMap::new();
    for row in &rows
    {
        let parent = row
            .path
            .rsplit_once('/')
            .map(|(parent, _)| parent)
            .unwrap_or("")
            .to_string();
        let extension = row
            .path
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase())
            .unwrap_or_default();
        groups.entry((parent, extension)).or_default().push(row);
    }
    for ((parent, extension), members) in groups
    {
        if members.len() < MATCH_MIN_MEMBERS || extension.is_empty()
        {
            continue;
        }
        let mentions_choice = members
            .iter()
            .any(|row| has_choice_marker_mention(&row.name, &row.description));
        if !mentions_choice
        {
            continue;
        }
        let listing: Vec<String> = members
            .iter()
            .map(|row| format!("`{}` ({})", row.name, row.description))
            .collect();
        let location = if parent.is_empty() {
            String::new()
        } else {
            format!(" under `{parent}`")
        };
        let detail = format!(
            "the readme describes {} alternatives{location}: {}; include only one",
            members.len(),
            listing.join(", ")
        );
        let first = members[0];
        let insight = readme_insight!(
            ReadmeInsightKind::OptionSet,
            "readme choice".to_string(),
            detail,
            ReadmeInsightMeta {
                source_readme: &first.readme,
                line_number: first.line,
                evidence: &first.evidence,
                confidence: BASIC_COPY_PROPOSAL_CONFIDENCE,
                rule_id: "readme.choice-table",
            },
        );
        insights.push(insight);
    }
}

struct ReadmeChoiceRow
{
    path: String,
    name: String,
    description: String,
    readme: String,
    line: usize,
    evidence: String,
}

struct ChoiceRowText
{
    name: String,
    description: String,
}

/// Parse a `name => description` (or `name -> description`) table row.
fn parse_choice_row(raw: &str) -> Option<ChoiceRowText>
{
    let line = raw.trim();
    if line.is_empty()
    {
        return None;
    }
    let (name, description) = line
        .split_once("=>")
        .or_else(|| line.split_once("->"))?;
    let name = name.trim();
    let description = description.trim();
    if name.is_empty() || description.is_empty()
    {
        return None;
    }
    return Some(ChoiceRowText {
        name: name.to_string(),
        description: description.to_string(),
    });
}

fn match_entry_by_name(report: &PackageReport, name: &str) -> Option<String>
{
    let name = name.to_ascii_lowercase();
    return report
        .entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .find(|path| {
            let file_name = path.rsplit('/').next().unwrap_or(path);
            file_name.eq_ignore_ascii_case(&name)
                || path.eq_ignore_ascii_case(&name)
        });
}

fn has_choice_marker_mention(name: &str, description: &str) -> bool
{
    let text = format!("{} {}", name, description).to_ascii_lowercase();
    return [
        "only",
        "full",
        "alternative",
        "choose",
        "version",
        "edition",
        "lite",
        "minimal",
        "standard",
        "replace",
        "add-on",
        "addon",
        "no meta",
    ]
    .iter()
    .any(|marker| text.contains(marker));
}

fn add_layout_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for layout in detected_layout_templates(report)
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

fn add_rule_pack_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    if !report.readme_instructions.is_empty()
    {
        let insight = readme_insight!(
            ReadmeInsightKind::Rule,
            "deterministic parser rules".to_string(),
            "used command verbs, fuzzy GTA SA targets, package contents, and confidence thresholds"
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

fn add_dry_run_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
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

fn add_override_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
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
