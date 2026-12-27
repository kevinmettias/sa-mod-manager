//! Quoted names in a readme line: their spans, and the package files and folders they name.

use super::{PackageReport, normalize_path, file_name, is_after_destination_preposition, listed_folder_source, name_words};

/// The package file a quoted file name refers to, preferring a file that
/// already sits under the instruction's target (the same file name can exist
/// in TBoGT/ and TLAD/), then the shallowest match.
pub(in crate::planning::analysis) fn quoted_file_source(report: &PackageReport, line: &str, target: Option<&str>) -> Option<String>
{
    let names = quoted_file_names_in_text(line);
    if names.is_empty()
    {
        return None;
    }
    let target = target.map(|target| normalize_path(target).to_ascii_lowercase());
    let under_target = |path: &str| {
        let Some(target) = target.as_deref() else
        {
            return false;
        };
        return path
            .to_ascii_lowercase()
            .contains(&format!("/{target}/"));
    };
    let mut matches = report
        .entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .filter(|path| names.contains(&file_name(&path.to_ascii_lowercase()).to_string()))
        .collect::<Vec<_>>();
    matches.sort_by(|left, right| {
        under_target(right)
            .cmp(&under_target(left))
            .then_with(|| left.len().cmp(&right.len()))
            .then_with(|| left.cmp(right))
    });
    let Some(first) = matches.first() else
    {
        return None;
    };
    let preference = under_target(first);
    let length = first.len();
    if matches.iter().any(|path| {
        return path != first && under_target(path) == preference && path.len() == length;
    })
    {
        return None;
    }
    return Some(first.clone());
}

/// The first quoted installer-package file the line names. Package names can
/// contain spaces ("Tunnel Light Fix for patch 7,8 and EFLC.oiv"), so this
/// reads whole quoted spans rather than the bare-file scanner.
pub(in crate::planning::analysis) fn installer_package_named_in_text(
    line: &str,
    context: &crate::game::GameContext,
) -> Option<String>
{
    return quoted_spans_in_text(line)
        .into_iter()
        .chain(line.split_whitespace().map(str::to_string))
        .find(|span| crate::planning::readme_prose::is_installer_name(span, context));
}

pub(in crate::planning::analysis) fn quoted_spans_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    return quoted_span_ranges(text)
        .into_iter()
        .map(|range| span_text(&characters, range))
        .filter(|name| !name.is_empty())
        .collect();
}

/// Every quoted name the sentence presents as a source: quoted spans whose
/// preceding words are not a destination preposition ("to \"modloader\" folder"
/// is a destination).
pub(in crate::planning::analysis) fn quoted_source_names_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    let mut names = Vec::new();
    for (open, close) in quoted_span_ranges(text)
    {
        let before = characters
            .get(..open.saturating_sub(1))
            .unwrap_or_default()
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        if is_after_destination_preposition(&before)
        {
            continue;
        }
        let name = span_text(&characters, (open, close));
        if !name.is_empty()
        {
            names.push(name);
        }
    }
    return names;
}

/// Quoted names that the sentence presents as folders ("the 'X' folder"),
/// skipping a name right after a destination preposition ("to \"modloader\"
/// folder").
pub(in crate::planning::analysis) fn quoted_folder_names_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    let mut names = Vec::new();
    for (open, close) in quoted_span_ranges(text)
    {
        let following = characters
            .get(close.saturating_add(1)..)
            .unwrap_or_default()
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        let following = following.trim_start();
        let names_a_folder = following.starts_with("folder") || following.starts_with("directory");
        let before = characters
            .get(..open.saturating_sub(1))
            .unwrap_or_default()
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        if !names_a_folder || is_after_destination_preposition(&before)
        {
            continue;
        }
        let name = span_text(&characters, (open, close));
        if !name.is_empty()
        {
            names.push(name);
        }
    }
    return names;
}

/// The package folder a quoted name refers to. A quoted path
/// ("Speedo/Extras") names the folder its last component names, inside
/// folders its other components name, wherever the package wraps it.
pub(in crate::planning::analysis) fn quoted_folder_source(name: &str, candidates: &[String], document_folder: &str) -> Option<String>
{
    let components = path_component_words(name);
    let (folder, parents) = components.split_last()?;
    let inside_parents = candidates
        .iter()
        .filter(|candidate| {
            let candidate_components = path_component_words(candidate);
            return candidate_components
                .split_last()
                .is_some_and(|(_, candidate_parents)| candidate_parents.ends_with(parents));
        })
        .cloned()
        .collect::<Vec<_>>();
    return listed_folder_source(folder, &inside_parents, document_folder);
}

/// Each component of a path, reduced to its words; empty components dropped.
pub(in crate::planning::analysis) fn path_component_words(path: &str) -> Vec<String>
{
    return path
        .to_ascii_lowercase()
        .replace('\\', "/")
        .split('/')
        .map(name_words)
        .filter(|words| !words.is_empty())
        .collect();
}

pub(in crate::planning::analysis) fn is_quote_character(character: char) -> bool
{
    return matches!(
        character,
        '"' | '\'' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}'
    );
}

/// Character ranges of each quoted span, between its quote characters.
pub(in crate::planning::analysis) fn quoted_span_ranges(text: &str) -> Vec<(usize, usize)>
{
    let characters = text.chars().collect::<Vec<_>>();
    let mut ranges = Vec::new();
    let mut index = 0;
    while let Some(&quote) = characters.get(index)
    {
        let content_start = index.saturating_add(1);
        if !is_quote_character(quote)
        {
            index = content_start;
            continue;
        }
        let close = characters
            .get(content_start..)
            .and_then(|rest| rest.iter().position(|character| *character == quote))
            .map(|length| content_start.saturating_add(length));
        let Some(close) = close else {
            return ranges;
        };
        ranges.push((content_start, close));
        index = close.saturating_add(1);
    }
    return ranges;
}

pub(in crate::planning::analysis) fn span_text(characters: &[char], range: (usize, usize)) -> String
{
    return characters
        .get(range.0..range.1)
        .unwrap_or_default()
        .iter()
        .collect::<String>()
        .trim()
        .to_string();
}

/// Matching heuristics shared by the analysis parts.
pub(in crate::planning::analysis) const MATCH_PAIR_INDEX: usize = 2;

pub(in crate::planning::analysis) const MATCH_MIN_STEM_CHARS: usize = 2;

pub(in crate::planning::analysis) const MATCH_MIN_EXTENSION_CHARS: usize = 2;

pub(in crate::planning::analysis) const MATCH_MAX_EXTENSION_CHARS: usize = 5;

/// File names a raw readme line quotes (`move "d3d9.dll" …`). The normalized
/// line strips dots and quotes, so this must read the original text. Only
/// quoted names are used: an unquoted `gta_sa.exe` usually locates the game
/// folder rather than naming a file to copy.
pub(crate) fn quoted_file_names_in_text(text: &str) -> Vec<String>
{
    let mut names: Vec<String> = Vec::new();
    for (index, segment) in text
        .split(['"', '\u{201c}', '\u{201d}', '\''])
        .enumerate()
    {
        if index % MATCH_PAIR_INDEX == 0
        {
            continue;
        }
        let lower = segment.trim().to_ascii_lowercase();
        if lower.contains(char::is_whitespace)
        {
            continue;
        }
        let Some((stem, extension)) = lower.rsplit_once('.') else {
            continue;
        };
        let plausible = stem.len() >= MATCH_MIN_STEM_CHARS
            && extension.len() >= MATCH_MIN_EXTENSION_CHARS
            && extension.len() <= MATCH_MAX_EXTENSION_CHARS
            && extension
                .chars()
                .all(|character| character.is_ascii_alphabetic());
        if plausible && !names.contains(&lower)
        {
            names.push(lower);
        }
    }
    return names;
}
