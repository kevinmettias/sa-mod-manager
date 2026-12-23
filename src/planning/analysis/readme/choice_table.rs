//! A readme table of payloads (`name => description`), read as one install choice per row.

use super::{PackageReport, ReadmeInsight, BTreeMap, MATCH_MIN_MEMBERS, build_readme_insight, ReadmeInsightKind, ReadmeInsightText, ReadmeInsightMeta, BASIC_COPY_PROPOSAL_CONFIDENCE, normalize_path};

/// A readme often lists the package's payloads as a table with a description
/// per file (`A.oiv => Full Mod`, `B.oiv => Only Sound Version`). Two described
/// files of the same kind in one folder, where the descriptions name a choice,
/// are alternatives the readme has already made explicit — surface that as an
/// option-set insight so the user picks one even though no folder rule sees it.
pub(in crate::planning::analysis) fn add_readme_choice_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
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
                line: index.saturating_add(1),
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
        let Some(first) = members.first() else {
            continue;
        };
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

pub(in crate::planning::analysis) struct ReadmeChoiceRow
{
    pub(in crate::planning::analysis) path: String,
    pub(in crate::planning::analysis) name: String,
    pub(in crate::planning::analysis) description: String,
    pub(in crate::planning::analysis) readme: String,
    pub(in crate::planning::analysis) line: usize,
    pub(in crate::planning::analysis) evidence: String,
}

pub(in crate::planning::analysis) struct ChoiceRowText
{
    pub(in crate::planning::analysis) name: String,
    pub(in crate::planning::analysis) description: String,
}

/// Parse a `name => description` (or `name -> description`) table row.
pub(in crate::planning::analysis) fn parse_choice_row(raw: &str) -> Option<ChoiceRowText>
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

pub(in crate::planning::analysis) fn match_entry_by_name(report: &PackageReport, name: &str) -> Option<String>
{
    let name = name.to_ascii_lowercase();
    let mut matches: Vec<String> = report
        .entries
        .iter()
        .filter(|entry| return !entry.is_dir)
        .map(|entry| return normalize_path(&entry.path))
        .filter(|path| {
            let file_name = path.rsplit('/').next().unwrap_or(path);
            return file_name.eq_ignore_ascii_case(&name) || path.eq_ignore_ascii_case(&name);
        })
        .collect();
    matches.sort();
    matches.dedup();
    if matches.len() == 1
    {
        return matches.pop();
    }
    return None;
}

pub(in crate::planning::analysis) fn has_choice_marker_mention(name: &str, description: &str) -> bool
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
