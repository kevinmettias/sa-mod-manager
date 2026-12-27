//! Compares each provider's copy of a conflicting file with the winner's: differing lines, byte identity, or why neither was read.

use super::{Serialize, LineAt, IndexedMod, locate_source_for_target, config_lines_unique_to, lines_unique_to, Path, fs, read_text_keeping_lines};

/// Text-file detail is bounded so `explain --diff` cannot stall on a huge log
/// or asset that happens to share a text extension.
pub(in crate::workspace::compat) const MAX_CONFLICT_TEXT_BYTES: u64 = 2 * 1024 * 1024;

/// Text formats any game may use; a game's own come from its package.
const CONFLICT_TEXT_EXTENSIONS: [&str; 13] = [
    "ini", "cfg", "txt", "xml", "json", "yml", "yaml", "dat", "csv", "lua", "js", "set", "md",
];

/// Whether a package declares the extension as text with one record to a line.
fn is_text_data_extension(extension: &str) -> bool
{
    return crate::settings::text_data_extensions()
        .iter()
        .any(|known| return known == extension);
}

/// One provider's file behind a conflicting target, and — for text files —
/// the settings lines the winner has that this provider lacks and the lines
/// this provider would have contributed that the winner overrides. This is
/// generic package/file detail: it applies to any adapter's content roots.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProviderDifference
{
    pub(crate) mod_id: String,
    /// "winner" for the surviving file, "loser" for a copy it replaces.
    pub(crate) role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source: Option<String>,
    /// `reference`, `identical`, `text`, `binary`, `missing` or `too-large`.
    pub(crate) comparison: String,
    /// Lines the winner sets that this provider does not.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) winner_lines: Vec<LineAt>,
    /// Lines this provider sets that the winner overrides.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) loser_lines: Vec<LineAt>,
}

pub(in crate::workspace::compat) fn provider_differences(
    mods: &[IndexedMod],
    target: &str,
    providers: &[String],
    winner_id: &str,
) -> Vec<ProviderDifference>
{
    let Some(winner_mod) = mods.iter().find(|indexed| indexed.id == winner_id) else {
        return Vec::new();
    };
    let winner_source = locate_source_for_target(winner_mod, target);
    let winner_text = conflict_text(target, winner_source.as_deref());
    let mut differences = vec![ProviderDifference {
        mod_id: winner_id.to_string(),
        role: "winner".to_string(),
        source: winner_source
            .as_deref()
            .map(|path| path.display().to_string()),
        comparison: if winner_source.is_some() { "reference" } else { "missing" }.to_string(),
        winner_lines: Vec::new(),
        loser_lines: Vec::new(),
    }];
    for provider in providers.iter().filter(|id| id.as_str() != winner_id)
    {
        let Some(indexed) = mods.iter().find(|mod_config| &mod_config.id == provider) else {
            continue;
        };
        let source = locate_source_for_target(indexed, target);
        let text = conflict_text(target, source.as_deref());
        let comparison = provider_comparison(&ProviderComparison {
            target,
            winner_source: winner_source.as_deref(),
            winner_text: winner_text.as_deref(),
            source: source.as_deref(),
            text: text.as_deref(),
        });
        let (winner_lines, loser_lines) = match (&winner_text, &text, comparison)
        {
            (Some(winner), Some(loser), "text") if winner != loser =>
            {
                if is_config_conflict_target(target)
                {
                    (
                        config_lines_unique_to(winner, loser),
                        config_lines_unique_to(loser, winner),
                    )
                }
                else
                {
                    (lines_unique_to(winner, loser), lines_unique_to(loser, winner))
                }
            }
            _ => (Vec::new(), Vec::new()),
        };
        differences.push(ProviderDifference {
            mod_id: provider.clone(),
            role: "loser".to_string(),
            source: source.as_deref().map(|path| path.display().to_string()),
            comparison: comparison.to_string(),
            winner_lines,
            loser_lines,
        });
    }
    return differences;
}

/// Largest pair of binary files the conflict review will read to prove them
/// identical. Above this, reading gigabytes of game archive on every review
/// would cost more than the answer is worth, so the target stays reported as
/// `binary` — identity is only ever claimed when proven.
pub(in crate::workspace::compat) const BINARY_COMPARE_LIMIT_BYTES: u64 = 32 * 1024 * 1024;

/// The inputs that decide how one provider's copy compares to the winner's.
/// Bundled so the classification reads as one question and keeps the parameter
/// count honest.
pub(in crate::workspace::compat) struct ProviderComparison<'a>
{
    pub(in crate::workspace::compat) target: &'a str,
    pub(in crate::workspace::compat) winner_source: Option<&'a Path>,
    pub(in crate::workspace::compat) winner_text: Option<&'a str>,
    pub(in crate::workspace::compat) source: Option<&'a Path>,
    pub(in crate::workspace::compat) text: Option<&'a str>,
}

pub(in crate::workspace::compat) fn conflict_text(target: &str, source: Option<&Path>) -> Option<String>
{
    let path = source?;
    if !is_text_conflict_target(target)
    {
        return None;
    }
    let metadata = fs::metadata(path).ok()?;
    if metadata.len() > MAX_CONFLICT_TEXT_BYTES
    {
        return None;
    }
    return Some(read_text_keeping_lines(path));
}

pub(in crate::workspace::compat) fn provider_comparison(context: &ProviderComparison<'_>) -> &'static str
{
    let Some(source) = context.source else {
        return "missing";
    };
    if let Some(loser) = context.text
    {
        let same_as_winner = context
            .winner_text
            .map(|winner| winner == loser)
            .unwrap_or(false);
        return if same_as_winner { "identical" } else { "text" };
    }
    if is_text_conflict_target(context.target)
    {
        return "too-large";
    }
    let proven = context
        .winner_source
        .and_then(|winner| files_are_identical(winner, source));
    return match proven
    {
        Some(true) => "identical",
        _ => "binary",
    };
}

/// Whether two files hold the same bytes: `None` when the comparison was not
/// attempted (unreadable, or larger than the review limit).
pub(in crate::workspace::compat) fn files_are_identical(left: &Path, right: &Path) -> Option<bool>
{
    let left_metadata = fs::metadata(left).ok()?;
    let right_metadata = fs::metadata(right).ok()?;
    if left_metadata.len() != right_metadata.len()
    {
        return Some(false);
    }
    if left_metadata.len() > BINARY_COMPARE_LIMIT_BYTES
    {
        return None;
    }
    let left_bytes = fs::read(left).ok()?;
    let right_bytes = fs::read(right).ok()?;
    return Some(left_bytes == right_bytes);
}

pub(crate) fn is_config_conflict_target(target: &str) -> bool
{
    let extension = target
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    let Some(extension) = extension else
    {
        return false;
    };
    // extension-vocabulary: allow: generic configuration and data formats the host diffs
    return matches!(extension.as_str(), "ini" | "cfg" | "dat" | "set") || is_text_data_extension(&extension);
}

pub(in crate::workspace::compat) fn is_text_conflict_target(target: &str) -> bool
{
    let extension = target.rsplit_once('.').map(|(_, extension)| extension);
    let Some(extension) = extension else {
        return false;
    };
    let extension = extension.to_ascii_lowercase();
    return CONFLICT_TEXT_EXTENSIONS.contains(&extension.as_str()) || is_text_data_extension(&extension);
}
