//! Infers a mod's game-version compatibility from version statements in its readme prose.

use super::{ModGameCompatibility, GameVersionRange, Path, AppError, state_directory, safe_name, read_mod_config_json, set_mod_game_compatibility};

/// A `x.y` version fragment is two characters.
pub(super) const VERSION_FRAGMENT_CHARS: usize = 2;

pub(super) const MAX_STATEMENT_CHARS: usize = 140;

pub(super) const MIN_SUPPORT_STATEMENTS: usize = 4;

pub(super) const CONFIDENCE_UNKNOWN: f32 = 0.5;

pub(super) const NEGATIVE: [&str; 12] = [
    "not compatible",
    "incompatible",
    "doesn't work",
    "does not work",
    "won't work",
    "will not work",
    "not supported",
    "unsupported",
    "not for",
    "don't use",
    "do not use",
    "crashes",
];

pub(super) const POSITIVE: [&str; 8] = [
    "requires",
    "required",
    "needs",
    "works with",
    "compatible with",
    "supports",
    "support for",
    "only works",
];

pub(super) const OTHER_SOFTWARE: [&str; 7] = [
    ".net",
    "net framework",
    "directx",
    "visual c",
    "vc++",
    "windows ",
    "java ",
];

pub(super) const OTHER_GAME: [&str; 5] = [
    "vice city",
    "gta iv",
    "gta 4",
    "gta v",
    "gta 5",
];

/// A compatibility statement from one readme document: explicit version
/// mentions paired with "requires"/"works with" (supported) or "not
/// compatible"/"do not use" (unsupported). Always `origin: "readme"`,
/// unconfirmed, and `warn`-only, so a guess never blocks a run.
pub(crate) fn compat_from_readme_text(
    name: &str,
    text: &str,
) -> Option<ModGameCompatibility>
{
    let document = text.to_ascii_lowercase();
    if !(document.contains("gta") || document.contains("san andreas"))
    {
        return None;
    }
    let mut supported = Vec::new();
    let mut unsupported = Vec::new();
    let mut evidence = Vec::new();
    'lines: for (index, line) in text.lines().enumerate()
    {
        for clause in clause_list(line)
        {
            let lower = clause.to_ascii_lowercase();
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if OTHER_SOFTWARE.iter().any(|marker| lower.contains(marker))
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                || OTHER_GAME.iter().any(|marker| lower.contains(marker))
            {
                continue;
            }
            let variants = variants_in_line(&lower);
            if variants.is_empty()
            {
                continue;
            }
            let negative = NEGATIVE.iter().any(|marker| lower.contains(marker));
            let positive = POSITIVE.iter().any(|marker| lower.contains(marker));
            if !negative && !positive
            {
                continue;
            }
            let statement = clause.trim().chars().take(MAX_STATEMENT_CHARS).collect::<String>();
            let range = GameVersionRange {
                adapter: Some("gta-sa".to_string()),
                variants: variants.iter().map(|variant| variant.to_string()).collect(),
                label: Some(statement.clone()),
                ..Default::default()
            };
            if negative
            {
                unsupported.push(range);
            }
            else
            {
                supported.push(range);
            }
            evidence.push(format!("{name} line {}: {statement}", index + 1));
            if supported.len() + unsupported.len() >= MIN_SUPPORT_STATEMENTS
            {
                break 'lines;
            }
        }
    }
    if supported.is_empty() && unsupported.is_empty()
    {
        return None;
    }
    return Some(ModGameCompatibility {
        supported,
        unsupported,
        mode: "warn".to_string(),
        origin: "readme".to_string(),
        confidence: CONFIDENCE_UNKNOWN,
        evidence: Some(evidence.join("; ")),
        confirmed: false,
    });
}

/// Split one readme line into clauses so "requires 1.0 US. Not for Steam."
/// yields a supported 1.0-US statement and a separate Steam statement. A period
/// only ends a clause when whitespace or the end follows, so `1.0.7` survives.
pub(super) fn clause_list(line: &str) -> Vec<&str>
{
    let mut clauses = Vec::new();
    let mut start = 0usize;
    let mut iter = line.char_indices().peekable();
    while let Some((index, character)) = iter.next()
    {
        let boundary = match character
        {
            ';' | ',' | '!' | '?' => true,
            '.' => iter
                .peek()
                .map(|(_, next)| next.is_whitespace())
                .unwrap_or(true),
            _ => false,
        };
        if boundary
        {
            clauses.push(&line[start..index]);
            start = index + character.len_utf8();
        }
    }
    if start < line.len()
    {
        clauses.push(&line[start..]);
    }
    return clauses;
}

/// Canonical SA variant ids named by one line. A bare 1.0 names both regional
/// builds; 1.01 only has the EU variant in the canonical set.
pub(super) fn variants_in_line(line: &str) -> Vec<&'static str>
{
    let lower = line.to_ascii_lowercase();
    let steam = lower.contains("steam") || has_version_token(&lower, "3.0");
    let v101 = has_version_token(&lower, "1.01");
    let v10 = has_version_token(&lower, "1.0");
    let mut variants = Vec::new();
    if steam
    {
        variants.push("sa-steam");
    }
    if v101
    {
        variants.push("sa-1.01-eu");
    }
    if v10
    {
        let eu = lower.contains(" eu") || lower.contains("europe");
        let us = lower.contains(" us") || lower.contains("(us") || lower.contains("usa");
        if us && !eu
        {
            variants.push("sa-1.0-us");
        }
        else if eu && !us
        {
            variants.push("sa-1.0-eu");
        }
        else
        {
            variants.push("sa-1.0-us");
            variants.push("sa-1.0-eu");
        }
    }
    return variants;
}

/// Whether `text` contains `token` as a whole version (not part of `1.0.7` or
/// `1.01` when asking for `1.0`).
pub(super) fn has_version_token(text: &str, token: &str) -> bool
{
    let bytes = text.as_bytes();
    return text.match_indices(token).any(|(index, _)| {
        let after = index + token.len();
        let before_digit = index > 0 && bytes[index - 1].is_ascii_digit();
        let before_dot_digit =
            index > 1
            && bytes[index - 1] == b'.'
            && bytes[index - VERSION_FRAGMENT_CHARS].is_ascii_digit();
        let after_digit = bytes.get(after).map(u8::is_ascii_digit).unwrap_or(false);
        let after_dot_digit = bytes.get(after) == Some(&b'.')
            && bytes.get(after + 1).map(u8::is_ascii_digit).unwrap_or(false);
        !(before_digit || before_dot_digit || after_digit || after_dot_digit)
    });
}

/// Fill `game_compatibility` from readme prose after an import, unless the user
/// (or a catalog) supplied an explicit, confirmed value. A stale unconfirmed
/// readme guess is replaced or cleared on re-import.
pub(crate) fn apply_readme_compat_heuristic(
    game_root: &Path,
    mod_id: &str,
    source_root: &Path,
) -> Result<(), AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let config = read_mod_config_json(&path)?;
    let heuristic_existing = config
        .game_compatibility
        .as_ref()
        .map(|compatibility| {
            compatibility.origin.eq_ignore_ascii_case("readme") && !compatibility.confirmed
        })
        .unwrap_or(false);
    if config.game_compatibility.is_some() && !heuristic_existing
    {
        return Ok(());
    }
    let detected = super::super::readme_scan::readme_documents(source_root)
        .iter()
        .find_map(|(name, text)| compat_from_readme_text(name, text));
    match (detected, heuristic_existing)
    {
        (Some(compatibility), _) =>
        {
            set_mod_game_compatibility(game_root, mod_id, Some(&compatibility))?;
        }
        (None, true) =>
        {
            set_mod_game_compatibility(game_root, mod_id, None)?;
        }
        (None, false) => {}
    }
    return Ok(());
}
