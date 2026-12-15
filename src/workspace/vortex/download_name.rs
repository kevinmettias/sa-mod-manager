//! Recovers a display name, version and Nexus id from a Vortex/Nexus download file name.

use super::{humanize_mod_name, Path, OsStr};

/// Filename-token shapes used to recover a Nexus id or version.
pub(super) const MIN_FILE_ID_DIGITS: usize = 9;

pub(super) const MAX_VERSION_TOKEN_DIGITS: usize = 7;

pub(super) const MAX_SHORT_TOKEN_DIGITS: usize = 2;

pub(super) struct ParsedVortexName
{
    pub(super) display_name: String,
    pub(super) version: Option<String>,
    pub(super) nexus_mod_id: Option<u64>,
}

/// Vortex/Nexus download names are commonly
/// `<name>-<mod-id>-<version>-<timestamp>.<ext>`, but the mod name and version
/// may themselves contain hyphens. Pick the largest plausible numeric token as
/// the mod id and keep the rest as name/version, then let a hosted refresh
/// replace the guess with the real page metadata.
pub(super) fn parse_vortex_file_name(file_name: &str) -> ParsedVortexName
{
    let stem = strip_archive_extension(file_name);
    let mut tokens: Vec<&str> = stem.split('-').map(str::trim).collect();
    if tokens
        .last()
        .is_some_and(|token| token.chars().all(|character| character.is_ascii_digit()) && token.len() >= MIN_FILE_ID_DIGITS)
    {
        tokens.pop();
    }
    let mut candidates: Vec<(usize, u64)> = Vec::new();
    for (index, token) in tokens.iter().enumerate()
    {
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if token.chars().all(|character| character.is_ascii_digit())
            && !token.is_empty()
            && token.len() <= MAX_VERSION_TOKEN_DIGITS
            && let Ok(value) = token.parse::<u64>()
        {
            candidates.push((index, value));
        }
    }
    let chosen = candidates
        .iter()
        .max_by_key(|(_, value)| *value)
        .copied();
    let Some((mod_index, mod_id)) = chosen
    else
    {
        return ParsedVortexName {
            display_name: humanize_mod_name(&stem),
            version: None,
            nexus_mod_id: None,
        };
    };
    let name_tokens: Vec<&str> = tokens.iter().take(mod_index).copied().collect();
    let mut version_tokens: Vec<&str> = tokens
        .iter()
        .skip(mod_index.saturating_add(1))
        .copied()
        .filter(|token| !token.is_empty())
        .collect();
    if version_tokens
        .first()
        .is_some_and(|token| token.eq_ignore_ascii_case("v"))
    {
        version_tokens.remove(0);
    }
    // A version written into the name (`Mod Loader v1.3.1-18-...`) belongs in
    // the version field, not the title.
    let mut name_text = name_tokens.join(" ");
    let mut trailing_version: Option<String> = None;
    if let Some((head, word)) = name_text.rsplit_once(' ')
    {
        if has_version_prefix(word)
        {
            trailing_version = Some(word.trim_start_matches(['v', 'V']).to_string());
            let kept = head.len();
            name_text.truncate(kept);
        }
    }
    let name = humanize_mod_name(name_text.trim());
    let version = format_vortex_version(&version_tokens).or(trailing_version);
    return ParsedVortexName {
        display_name: if name.trim().is_empty() {
            humanize_mod_name(&stem)
        } else {
            name
        },
        version,
        nexus_mod_id: Some(mod_id),
    };
}

pub(super) fn strip_archive_extension(file_name: &str) -> String
{
    let lower = file_name.to_ascii_lowercase();
    for extension in [".tar.gz", ".tar.bz2", ".tar.xz", ".tgz", ".tbz2", ".txz"]
    {
        // ASCII lowercasing keeps every byte offset, so the stem's length in
        // `lower` is its length in `file_name`.
        if let Some(stem) = lower.strip_suffix(extension)
        {
            return file_name[..stem.len()].to_string();
        }
    }
    return Path::new(file_name)
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or(file_name)
        .to_string();
}

pub(super) fn has_version_prefix(token: &str) -> bool
{
    let mut characters = token.chars();
    let Some(first) = characters.next()
    else
    {
        return false;
    };
    return (first == 'v' || first == 'V') && characters.next().is_some_and(|next| next.is_ascii_digit());
}

pub(super) fn format_vortex_version(tokens: &[&str]) -> Option<String>
{
    let tokens: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty()
    {
        return None;
    }
    let all_small_digits = tokens
        .iter()
        .all(|token| token.len() <= MAX_SHORT_TOKEN_DIGITS && token.chars().all(|character| character.is_ascii_digit()));
    let joined = if all_small_digits {
        tokens.join(".")
    }
    else
    {
        tokens.join("-")
    };
    let trimmed = joined.trim_matches(['-', '.']).to_string();
    return if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    };
}
