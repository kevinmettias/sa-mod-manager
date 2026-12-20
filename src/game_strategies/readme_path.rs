//! Readme path strategy: turning a path a readme spells out into a game-relative destination.

#[cfg(test)]
use crate::game::GameAdapterId;
use std::path::{Path, PathBuf};
#[cfg(test)]
use super::overlay::{
    GTA_IV_OVERLAY_FOLDERS, GTA_IV_ROOT_ALIASES, GTA_V_OVERLAY_FOLDERS, GTA_V_ROOT_ALIASES,
    SA_OVERLAY_FOLDERS, SA_ROOT_ALIASES, SAINTS_ROW_OVERLAY_FOLDERS,
};

pub(super) fn absolute_path_target(
    game_root: &Path,
    line: &str,
    root_aliases: &[&str],
    overlay_folders: &[&str],
) -> Option<PathBuf>
{
    let slashed = line.replace(['\\', '>'], "/");
    let lower = slashed.to_ascii_lowercase();
    let has_backslash = line.contains('\\');
    let mut candidates: Vec<(usize, bool)> = Vec::new();
    for alias in root_aliases
    {
        if let Some(index) = word_boundary_index(&lower, alias)
        {
            candidates.push((index, true));
        }
    }
    for folder in overlay_folders
    {
        if let Some(index) = word_boundary_index(&lower, folder)
        {
            candidates.push((index, false));
        }
    }
    candidates.sort_by_key(|(index, _)| *index);
    // A game-name alias is the anchor of an absolute path; an overlay word
    // before it is part of the sentence ("Copy update folder to X:\Grand Theft
    // Auto V\") and names the thing being copied, not a destination segment.
    let alias_anchor = candidates
        .iter()
        .find(|(_, is_alias)| *is_alias)
        .map(|(index, _)| *index);
    let candidates = match alias_anchor
    {
        Some(index) => vec![(index, true)],
        None => candidates,
    };
    for (index, is_alias) in candidates
    {
        let tail = trim_path_tail(&slashed[index..]);
        if !has_backslash && !tail.contains('/')
        {
            continue;
        }
        let relative = if is_alias
        {
            tail.split_once('/')
                .map(|(_, rest)| rest.trim_start_matches('/').to_string())
                .unwrap_or_default()
        }
        else
        {
            tail.to_string()
        };
        let relative = tighten_path_segments(&relative);
        if relative.is_empty()
        {
            // A path that names only the game root ("X:\Grand Theft Auto V\")
            // is the root itself, not an unresolved destination. Require a
            // path-like prefix so a prose mention of the game name is not
            // turned into a destination.
            if is_alias && is_path_context_before_alias(&slashed[..index])
            {
                return Some(game_root.join("."));
            }
            continue;
        }
        return Some(game_root.join(relative));
    }
    return None;
}

#[cfg(test)]
impl GameAdapterId
{
    /// The vocabulary readmes use for this install's root folder (`GTA 5`,
    /// `GTAV`, `Grand Theft Auto V`), so a prose line that names the game
    /// folder resolves to the root. The mapping belongs to the adapter, not to
    /// the generic readme parser.
    pub(crate) fn root_aliases(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &SA_ROOT_ALIASES,
            GameAdapterId::GtaIv => &GTA_IV_ROOT_ALIASES,
            GameAdapterId::GtaV => &GTA_V_ROOT_ALIASES,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                &[]
            }
        };
    }

    /// The game-relative destination a readme line spells out as a path, using
    /// this adapter's overlay folders and install-name aliases. A line such as
    /// `x:\Grand Theft Auto V\update\x64\dlcpacks` yields `update/x64/dlcpacks`;
    /// the drive letter, install-name alias and wrapper prose around it are
    /// ignored. Returns `None` when the line has no path-like token for this
    /// adapter, so ordinary prose ("copy the data folder") cannot invent a
    /// destination.
    pub(crate) fn readme_path_target(self, game_root: &Path, line: &str) -> Option<PathBuf>
    {
        let (root_aliases, overlay_folders) = match self
        {
            GameAdapterId::GtaSa => (&SA_ROOT_ALIASES[..], &SA_OVERLAY_FOLDERS[..]),
            GameAdapterId::GtaIv => (&GTA_IV_ROOT_ALIASES[..], &GTA_IV_OVERLAY_FOLDERS[..]),
            GameAdapterId::GtaV => (&GTA_V_ROOT_ALIASES[..], &GTA_V_OVERLAY_FOLDERS[..]),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                (&[] as &[&str], &SAINTS_ROW_OVERLAY_FOLDERS[..])
            }
        };
        return absolute_path_target(game_root, line, root_aliases, overlay_folders);
    }
}

/// Whether the text before a game-name alias looks like the start of a path
/// rather than prose: an absolute drive path or a folder separator. A sentence
/// such as "This mod is for Grand Theft Auto V" has neither.
pub(super) fn is_path_context_before_alias(prefix: &str) -> bool
{
    return prefix.is_empty() || prefix.contains(':') || prefix.contains('/');
}

/// A readme often spaces the separators of a game path ("GTAIV // pc // anim
/// // anim.img"). Each segment is trimmed and empty segments dropped, so the
/// destination is one clean relative path instead of prose with slashes.
pub(crate) fn tighten_path_segments(relative: &str) -> String
{
    return relative
        .split('/')
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/");
}

/// Index of `word` in `lower` on whole word boundaries, so `iv` does not match
/// inside `driver` and `mods` does not match inside `modsets`.
pub(super) fn word_boundary_index(lower: &str, word: &str) -> Option<usize>
{
    return lower
        .char_indices()
        .map(|(start, _)| start)
        .find(|start| is_whole_word_at(lower, word, *start));
}

/// Whether `word` starts at byte `start` of `lower` with no letter or digit
/// touching it on either side.
fn is_whole_word_at(lower: &str, word: &str, start: usize) -> bool
{
    let Some((before, rest)) = lower.split_at_checked(start) else
    {
        return false;
    };
    let Some(after) = rest.strip_prefix(word) else
    {
        return false;
    };
    let before_ok = !before
        .chars()
        .next_back()
        .is_some_and(|character| character.is_ascii_alphanumeric());
    let after_ok = !after
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_alphanumeric());
    return before_ok && after_ok;
}

/// Strip prose punctuation a readme puts after a path (`…\dlcpacks).`) and
/// anything after a sentence-ending phrase.
pub(crate) fn trim_path_tail(text: &str) -> &str
{
    let mut end = text.len();
    for (index, character) in text.char_indices()
    {
        if matches!(character, ',' | ';' | ')' | ']' | '"' | '\'')
        {
            end = index;
            break;
        }
    }
    let tail = &text[..end];
    let lower = tail.to_ascii_lowercase();
    // Prose after the path ("…\dlcpacks and copy the files") is not part of it.
    // A spaced dash introduces prose too ("…\common\data – and extract").
    let prose = [
        " and ", " then ", " to ", " into ", " from ", " with ", " so ", " for ", " - ",
        " – ", " — ",
    ]
        .iter()
        .filter_map(|phrase| lower.find(phrase))
        .filter(|index| lower[..*index].contains('/'))
        .min()
        .unwrap_or(tail.len());
    let path = tail[..prose]
        .trim()
        .trim_end_matches(['.', ',', ';', ':', ')', ']', '"', '\'']);
    return without_folder_noun(path);
}

/// A readme names a path as a folder ("…\CLEO folder", "…/data/maps folder
/// please"): the noun, and the prose after it, end the last segment. Earlier
/// segments keep their spaces (`Grand Theft Auto V`, `Main Files`).
pub(super) fn without_folder_noun(path: &str) -> &str
{
    let last_start = path.rfind(['/', '\\']).map_or(0, |separator| separator.saturating_add(1));
    let Some(last) = path.get(last_start..) else {
        return path;
    };
    let lower = last.to_ascii_lowercase();
    let noun_at = FOLDER_NOUNS.iter().filter_map(|noun| spaced_word_index(&lower, noun)).min();
    let Some(offset) = noun_at else {
        return path;
    };
    return path.get(..last_start.saturating_add(offset)).map_or(path, str::trim_end);
}

/// Where ` word` stands in `lower` as a word of its own after a space: the
/// index of that space. `my_folder` and `folders2` hold no such word.
pub(super) fn spaced_word_index(lower: &str, word: &str) -> Option<usize>
{
    let needle = format!(" {word}");
    return lower.match_indices(&needle).map(|(start, _)| start).find(|start| {
        let end = start.saturating_add(needle.len());
        let next = lower.get(end..).and_then(|rest| rest.chars().next());
        return next.is_none_or(|character| !character.is_ascii_alphanumeric());
    });
}

/// The words a readme puts after a path it names as a folder.
pub(super) const FOLDER_NOUNS: [&str; 5] = ["folder", "folders", "directory", "directories", "dir"];
