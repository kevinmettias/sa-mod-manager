//! Skip and winner pattern normalization and case-folded wildcard matching.

use super::Path;

/// Whether a profile `skip_files` pattern matches this relative source path.
/// A pattern with a slash matches the full relative path; a bare name matches
/// the file name. `*` and `?` wildcards are supported, case-insensitively.
/// Whether a profile `skip_files` pattern holds back a file. `path` is where a
/// run places it, relative to the game root. A bare name matches the file
/// name; one ending in `/` matches every file in that folder; a pattern with
/// folders matches the path's trailing folders and name,
/// so `data/handling.cfg` holds the file back whichever root places it there:
/// a root whose source is `data` itself, the package root, or a mod sandboxed
/// in `modloader/<mod>/data/`. (Matched against the path below the root's
/// source, the pattern missed every root that did not keep `data/` below it.)
pub(crate) fn should_skip_file(patterns: &[String], path: &Path) -> bool
{
    let path = path.to_string_lossy().replace('\\', "/");
    let path = path.trim_start_matches("./");
    let file_name = path.rsplit('/').next().unwrap_or(path);
    return patterns.iter().any(|pattern| {
        let Some(pattern) = normalized_pattern(pattern) else {
            return false;
        };
        let pattern = pattern.as_str();
        if !pattern.contains('/')
        {
            return is_wildcard_match(pattern, file_name);
        }
        // Every tail of the path that starts at a folder boundary.
        let mut tail = path;
        // unbounded-loop: allow: each pass moves past one more `/` of a finite path and stops at the last
        loop
        {
            if is_wildcard_match(pattern, tail)
            {
                return true;
            }
            let Some((_, rest)) = tail.split_once('/') else {
                return false;
            };
            tail = rest;
        }
    });
}

/// Whether a `winners` pattern matches a game-root-relative destination. A
/// pattern with a slash matches the full relative path; a bare name matches the
/// file name. `*` and `?` wildcards are supported, case-insensitively.
pub(crate) fn is_winner_pattern_match(pattern: &str, relative: &str) -> bool
{
    let Some(pattern) = normalized_pattern(pattern) else {
        return false;
    };
    let pattern = pattern.as_str();
    let relative = relative.replace('\\', "/");
    return if pattern.contains('/')
    {
        is_wildcard_match(pattern, &relative)
    }
    else
    {
        let file_name = relative.rsplit('/').next().unwrap_or(&relative);
        is_wildcard_match(pattern, file_name)
    };
}

/// What two skip or winner patterns share when a run matches them alike: the
/// pattern as matched, case folded as matched. Replacing or removing one by
/// its spelling instead left a twin that still matched.
pub(crate) fn pattern_identity(pattern: &str) -> Option<String>
{
    return normalized_pattern(pattern).map(|pattern| pattern.to_lowercase());
}

/// A skip or winner pattern as both are matched: `/` separators and no
/// leading `./` or `/` (a pattern typed from the game folder names the same
/// path). One ending in a separator names every file in that folder; it
/// matched no file at all, so a skipped folder was still copied.
pub(super) fn normalized_pattern(pattern: &str) -> Option<String>
{
    let pattern = pattern.trim().replace('\\', "/");
    let pattern = pattern.trim_start_matches("./").trim_start_matches('/');
    if pattern.is_empty()
    {
        return None;
    }
    if pattern.ends_with('/')
    {
        return Some(format!("{pattern}*"));
    }
    return Some(pattern.to_string());
}

pub(super) fn is_wildcard_match(pattern: &str, text: &str) -> bool
{
    // Folded as the file system and the run fold destinations (Unicode, as
    // NTFS does): a pattern in another case names the same file.
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pattern_index, mut text_index) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut star_text = 0usize;
    while let Some(&text_character) = text.get(text_index)
    {
        let pattern_character = pattern.get(pattern_index).copied();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if pattern_character == Some('?') || pattern_character == Some(text_character)
        {
            pattern_index = pattern_index.saturating_add(1);
            text_index = text_index.saturating_add(1);
        }
        else if pattern_character == Some('*')
        {
            star = Some(pattern_index);
            pattern_index = pattern_index.saturating_add(1);
            star_text = text_index;
        }
        else if let Some(star_index) = star
        {
            pattern_index = star_index.saturating_add(1);
            star_text = star_text.saturating_add(1);
            text_index = star_text;
        }
        else
        {
            return false;
        }
    }
    while pattern.get(pattern_index) == Some(&'*')
    {
        pattern_index = pattern_index.saturating_add(1);
    }
    return pattern_index == pattern.len();
}
