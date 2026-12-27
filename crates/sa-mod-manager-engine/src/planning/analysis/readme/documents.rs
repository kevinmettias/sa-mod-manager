//! Reads a package's readme documents, their injectable data tables and context hints, and tells changelogs apart.

use super::{PackageReport, AppError, is_change_log_name, read_package_text_file, document_text, ReadmeDocument, BTreeSet};

/// How many readmes are parsed per package. Documents whose content declares
/// installation come first (see `classify_entries`); the rest is a bounded
/// sample, because parsing every option readme let their "copy Optionals -> ."
/// prose collide with the real plan.
pub(in crate::planning::analysis) const README_SAMPLE_LIMIT: usize = 12;

pub(in crate::planning::analysis) const INJECTABLE_TABLE_MIN_NUMBERS: usize = 8;

pub(in crate::planning::analysis) const MAX_README_BYTES: usize = 16 * 1024;

pub(in crate::planning::analysis) fn collect_readme_documents(report: &mut PackageReport) -> Result<(), AppError>
{
    let mut documents = Vec::new();
    let mut injectable = Vec::new();
    for readme in report.readmes.iter().take(README_SAMPLE_LIMIT).filter(|readme| !is_change_log_name(readme))
    {
        if let Some(raw) = read_package_text_file(&report.package, readme, MAX_README_BYTES)?
        {
            // Word/HTML install notes carry the same instructions as .txt; strip
            // the markup before any readme analysis sees them.
            let text = document_text(readme, &raw);
            add_readme_context_hints(&text, &mut report.context_hints);
            // ModLoader's std.data claims `.txt` and scans readmes for pasteable
            // data lines (handling/weapon/carcols/…), so a readme full of data can
            // silently inject it once the mod is under `modloader/`. Flag it.
            if has_readme_injectable_table(&text)
            {
                injectable.push(readme.clone());
            }
            documents.push(ReadmeDocument {
                path: readme.clone(),
                text,
            });
        }
    }
    for readme in injectable
    {
        report.risks.insert(format!(
            "readme `{readme}` contains data-table lines; a loader configuration may scan .txt files \
             and inject them as game data — review before installing as loader content"
        ));
    }
    report.readme_documents = documents;
    return Ok(());
}

/// Whether a readme's text carries lines that look like GTA data-table rows (the
/// kind ModLoader's std.data pastes from `.txt`). Conservative: a non-comment line
/// with many numeric fields is the signature of handling.cfg / weapon.dat rows and
/// almost never appears in prose, keeping false positives low.
pub(in crate::planning::analysis) fn has_readme_injectable_table(text: &str) -> bool
{
    return text.lines().any(|raw| {
        let line = raw.trim();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || line.starts_with("//")
        {
            return false;
        }
        let numeric = line
            .split(|character: char| character.is_whitespace() || character == ',')
            .filter(|token| {
                let t = token.trim();
                !t.is_empty() && t.parse::<f64>().is_ok()
            })
            .count();
        numeric >= INJECTABLE_TABLE_MIN_NUMBERS
    });
}

/// A changelog or release-notes document: history prose, never install steps.
pub(in crate::planning::analysis) fn is_change_log_document(path: &str) -> bool
{
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = match name.rsplit_once('.')
    {
        Some((stem, _)) => stem,
        None => name,
    };
    let words = stem
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    return matches!(
        words.as_str(),
        "changelog"
            | "change log"
            | "changes"
            | "history"
            | "news"
            | "release notes"
            | "releasenotes"
            | "whats new"
            | "what s new"
    );
}

pub(in crate::planning::analysis) fn add_readme_context_hints(text: &str, hints: &mut BTreeSet<String>)
{
    let lower = text.to_ascii_lowercase();
    if crate::declared_names::script_component_words()
        .iter()
        .any(|word| lower.contains(word))
    {
        hints.insert("readme mentions script install requirements".to_string());
    }
    if crate::declared_names::loader_component_words()
        .iter()
        .any(|word| lower.contains(word))
    {
        hints.insert("readme mentions loader install support".to_string());
    }
    if crate::declared_names::plugin_extensions()
        .iter()
        .any(|extension| return lower.contains(&format!("{extension} loader")))
        || crate::declared_names::component_suffix_mentioned(&lower, "plugin")
    {
        hints.insert("readme mentions plugin install requirements".to_string());
    }
    if lower.contains("copy") && lower.contains("root")
    {
        hints.insert("readme mentions copying files to the game root".to_string());
    }
}
