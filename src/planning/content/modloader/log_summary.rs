//! A best-effort summary of modloader.log: the version banner and the error and warning lines.

use super::{Path, read_text_any_encoding_capped};

/// Read and summarize `<game_root>/modloader/modloader.log`, if present.
pub(crate) fn read_modloader_log(game_root: &Path) -> Option<ModLoaderLogSummary>
{
    let path = game_root.join("modloader").join("modloader.log");
    // ModLoader writes the log in the system code page, with each mod folder's
    // name in it; read only as UTF-8, one Cyrillic name hid every error.
    let (text, _encoding) = read_text_any_encoding_capped(&path, MAX_MODLOADER_LOG_BYTES).ok()?;
    return Some(parse_modloader_log(&text));
}

/// ModLoader caps `modloader.log` at 5 MiB; read with headroom above that and
/// refuse anything larger rather than loading an unbounded file.
pub(in crate::planning::content) const MAX_MODLOADER_LOG_BYTES: u64 = 8 * 1024 * 1024;

/// How many warning/error lines to keep — enough to be useful in the viewer
/// without letting a spammy log dictate memory.
pub(in crate::planning::content) const MAX_LOG_LINES: usize = 100;

/// A best-effort read of what ModLoader actually did on the last launch, scraped
/// from `modloader/modloader.log`. The log is free-form, plugin-authored text
/// with no stable schema, so this is a heuristic summary — the `modloader.ini`
/// the manager writes remains the source of truth for intended state; this is the
/// after-the-fact reality check (did a mod fail to load, was something ignored).
#[derive(Clone, Debug, Default)]
pub(crate) struct ModLoaderLogSummary
{
    /// The ModLoader version from the log's session banner, if found.
    pub(crate) version: Option<String>,
    /// Lines that read as errors/failures (capped).
    pub(crate) errors: Vec<String>,
    /// Lines that read as warnings/skips (capped).
    pub(crate) warnings: Vec<String>,
    /// True when more error/warning lines existed than were kept.
    pub(crate) truncated: bool,
}

impl ModLoaderLogSummary
{
    pub(crate) fn is_clean(&self) -> bool
    {
        return self.errors.is_empty() && self.warnings.is_empty();
    }
}

/// Scrape a ModLoader log into a summary. Heuristic and deliberately
/// conservative: it pulls the version banner and the lines that read as
/// errors/warnings, and never claims more than the free-text log supports.
pub(crate) fn parse_modloader_log(text: &str) -> ModLoaderLogSummary
{
    let mut summary = ModLoaderLogSummary::default();
    for raw in text.lines()
    {
        let line = raw.trim().trim_matches('=').trim();
        if line.is_empty()
        {
            continue;
        }
        if summary.version.is_none()
            && let Some(version) = parse_modloader_log_version(line)
        {
            summary.version = Some(version);
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if is_log_error_line(&lower)
        {
            push_log_line(&mut summary.errors, line, &mut summary.truncated);
        }
        else if is_log_warning_line(&lower)
        {
            push_log_line(&mut summary.warnings, line, &mut summary.truncated);
        }
    }
    return summary;
}

/// Extract a `Mod Loader X.Y.Z` version from a banner line, if present.
pub(in crate::planning::content) fn parse_modloader_log_version(line: &str) -> Option<String>
{
    let banner = "mod loader ";
    let lower = line.to_ascii_lowercase();
    let idx = lower.find(banner)?;
    let after = line.get(idx..)?.get(banner.len()..)?.trim_start();
    let token: String = after
        .chars()
        .take_while(|character| character.is_ascii_digit() || *character == '.')
        .collect();
    return if token.chars().next().is_some_and(|character| character.is_ascii_digit())
    {
        Some(token)
    }
    else
    {
        None
    };
}

pub(in crate::planning::content) fn is_log_error_line(lower: &str) -> bool
{
    return [
        "error",
        "failed",
        "failure",
        "could not",
        "couldn't",
        "cannot",
        "unable to",
    ]
    .iter()
    .any(|needle| lower.contains(needle));
}

pub(in crate::planning::content) fn push_log_line(bucket: &mut Vec<String>, line: &str, truncated: &mut bool)
{
    if bucket.len() >= MAX_LOG_LINES
    {
        *truncated = true;
        return;
    }
    bucket.push(line.to_string());
}

pub(in crate::planning::content) fn is_log_warning_line(lower: &str) -> bool
{
    return [
        "warning",
        "warn:",
        "ignoring",
        "ignored",
        "skipping",
        "skipped",
        "deprecated",
    ]
    .iter()
    .any(|needle| lower.contains(needle));
}
