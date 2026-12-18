//! Each readme line with its paragraph, section and wrapped continuation, and the context text built from them.

use super::{normalize_readme_line, is_readme_section_heading, opened_archive_destination, navigated_folder_destination, DESTINATION_MARKERS, GameAdapterId};

pub(in crate::planning::analysis) struct ReadmeLineContext
{
    pub(in crate::planning::analysis) line_number: usize,
    pub(in crate::planning::analysis) original: String,
    pub(in crate::planning::analysis) normalized: String,
    pub(in crate::planning::analysis) paragraph: String,
    pub(in crate::planning::analysis) paragraph_original: String,
    pub(in crate::planning::analysis) section: Option<String>,
    /// The next non-empty line when this one trails off with a connector
    /// ("copy the folder to", "go to :"), so a path on the following line
    /// still completes the instruction.
    pub(in crate::planning::analysis) continuation: Option<String>,
    /// The game-relative folder a step header above navigated to ("Navigate to
    /// \common\data"), so a following line that says only "into the folder"
    /// still has a destination.
    pub(in crate::planning::analysis) step_folder: Option<String>,
    /// The game-relative archive a step header above opened ("Open
    /// resident.rpf located in \pc\audio\Sfx"), so a following "drag & drop …
    /// into the archive" line has a destination.
    pub(in crate::planning::analysis) step_archive: Option<String>,
}

pub(in crate::planning::analysis) fn readme_line_contexts(text: &str) -> Vec<ReadmeLineContext>
{
    let mut section = None;
    let mut step_folder = None;
    let mut step_archive = None;
    let mut contexts = Vec::new();
    let lines = text.lines().collect::<Vec<_>>();
    for (idx, line) in lines.iter().enumerate()
    {
        let trimmed = line.trim();
        if trimmed.is_empty()
        {
            continue;
        }
        let normalized = normalize_readme_line(trimmed);
        if is_readme_section_heading(&normalized)
        {
            section = Some(normalized.clone());
            continue;
        }
        if let Some(archive) = opened_archive_destination(trimmed)
        {
            step_archive = Some(archive);
            step_folder = None;
        }
        else if let Some(folder) = navigated_folder_destination(trimmed)
        {
            step_folder = Some(folder);
            step_archive = None;
        }
        contexts.push(ReadmeLineContext {
            line_number: idx.saturating_add(1),
            original: trimmed.to_string(),
            normalized,
            paragraph: readme_paragraph_context(&lines, idx),
            paragraph_original: readme_paragraph_context_original(&lines, idx),
            section: section.clone(),
            continuation: readme_line_continuation(&lines, idx),
            step_folder: step_folder.clone(),
            step_archive: step_archive.clone(),
        });
    }
    return contexts;
}

/// The lines of the paragraph holding line `index`: that line and the
/// paragraph-text lines directly above and below it.
fn readme_paragraph_lines<'text>(lines: &'text [&'text str], index: usize) -> &'text [&'text str]
{
    let Some((above, from_index)) = lines.split_at_checked(index) else {
        return &[];
    };
    let lines_above = above
        .iter()
        .rev()
        .take_while(|line| has_readme_line_paragraph_text(line))
        .count();
    let lines_below = from_index
        .iter()
        .skip(1)
        .take_while(|line| has_readme_line_paragraph_text(line))
        .count();
    let start = index.saturating_sub(lines_above);
    let end = index.saturating_add(lines_below);
    return lines.get(start..=end).unwrap_or_default();
}

pub(in crate::planning::analysis) fn readme_paragraph_context(lines: &[&str], index: usize) -> String
{
    return readme_paragraph_lines(lines, index)
        .iter()
        .map(|line| normalize_readme_line(line.trim()))
        .filter(|line| !line.is_empty() && !is_readme_section_heading(line))
        .collect::<Vec<_>>()
        .join(" ");
}

/// The paragraph as the author wrote it (case and punctuation preserved), for
/// evidence that will be shown back to the user.
pub(in crate::planning::analysis) fn readme_paragraph_context_original(lines: &[&str], index: usize) -> String
{
    return readme_paragraph_lines(lines, index)
        .iter()
        .map(|line| line.trim())
        .filter(|line| {
            !line.is_empty() && !is_readme_section_heading(&normalize_readme_line(line))
        })
        .collect::<Vec<_>>()
        .join("\n");
}

/// The next non-empty line when this line ends in a connector, so a readme that
/// wraps a path onto the following line ("copy the miura folder to" /
/// "x:\Grand Theft Auto V\update\x64\dlcpacks") still yields one instruction.
/// An unfinished sentence wrapped just before its destination ("Copy the files
/// from the data folder" / "to your modloader folder.") continues the same
/// way; a finished one followed by "To uninstall, …" does not.
pub(in crate::planning::analysis) fn readme_line_continuation(lines: &[&str], index: usize) -> Option<String>
{
    let original = lines.get(index)?.trim();
    let current = normalize_readme_line(original);
    let connector = current.ends_with(" to")
        || current.ends_with(" into")
        || current.ends_with(" in")
        || current.ends_with(" at")
        || current.ends_with(':');
    let unfinished = !original.ends_with(['.', '!', '?', ';', ')']);
    for line in lines.iter().skip(index.saturating_add(1))
    {
        let trimmed = line.trim();
        if trimmed.is_empty()
        {
            continue;
        }
        let normalized = normalize_readme_line(trimmed);
        if is_readme_section_heading(&normalized)
        {
            return None;
        }
        let leads_with_destination = normalized
            .split_whitespace()
            .next()
            .is_some_and(|word| DESTINATION_MARKERS.contains(&word));
        let wrapped_destination = unfinished && leads_with_destination;
        // A bare download link on the next line belongs to this instruction
        // ("FIRST, use this mod and install it." / "https://…").
        let download_link = crate::planning::readme_prose::is_download_link_line(trimmed);
        let continues_instruction = connector || wrapped_destination || download_link;
        if continues_instruction
        {
            return Some(trimmed.to_string());
        }
        return None;
    }
    return None;
}

pub(in crate::planning::analysis) fn has_readme_line_paragraph_text(line: &str) -> bool
{
    return !line.trim().is_empty();
}

pub(in crate::planning::analysis) struct ReadmeLineInputs<'a>
{
    pub(in crate::planning::analysis) source_candidates: &'a [String],
    pub(in crate::planning::analysis) adapter: Option<GameAdapterId>,
    /// Readme-usable names for the game's install folder ("gta san andreas").
    pub(in crate::planning::analysis) game_root_aliases: &'a [String],
    pub(in crate::planning::analysis) game_context: &'a crate::game::GameContext,
}

/// The instruction line plus a wrapped following line (when the line trails
/// off with a connector), normalized for matching.
pub(in crate::planning::analysis) fn readme_local_context(context: &ReadmeLineContext, line: &str) -> String
{
    return match &context.continuation
    {
        Some(continuation) => format!("{line} {}", normalize_readme_line(continuation)),
        None => line.to_string(),
    };
}

pub(in crate::planning::analysis) struct ReadmeContextParts<'a>
{
    pub(in crate::planning::analysis) line: &'a str,
    pub(in crate::planning::analysis) paragraph: &'a str,
    pub(in crate::planning::analysis) section: &'a Option<String>,
}

pub(in crate::planning::analysis) fn combined_readme_context(context: ReadmeContextParts<'_>) -> String
{
    let line = context.line;
    let paragraph = context.paragraph;
    let section = context.section;
    let mut parts = Vec::new();
    if let Some(section) = section
    {
        parts.push(section.as_str());
    }
    if !paragraph.is_empty()
    {
        parts.push(paragraph);
    }
    if !parts.contains(&line)
    {
        parts.push(line);
    }
    return parts.join(" ");
}
