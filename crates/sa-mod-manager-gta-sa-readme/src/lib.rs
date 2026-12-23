//! Reads GTA San Andreas version compatibility statements from mod readme prose.

/// How many characters of one statement are kept as its label.
const MAX_STATEMENT_CHARS: usize = 140;
/// Statements required before the readme yields a compatibility guess.
const MIN_SUPPORT_STATEMENTS: usize = 4;
/// Confidence for an unconfirmed readme guess.
const CONFIDENCE_UNKNOWN: f32 = 0.5;

const NEGATIVE: [&str; 12] = [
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

const POSITIVE: [&str; 8] = [
    "requires",
    "required",
    "needs",
    "works with",
    "compatible with",
    "supports",
    "support for",
    "only works",
];

const OTHER_SOFTWARE: [&str; 7] = [
    ".net",
    "net framework",
    "directx",
    "visual c",
    "vc++",
    "windows ",
    "java ",
];

const OTHER_GAME: [&str; 5] = [
    "vice city",
    "gta iv",
    "gta 4",
    "gta v",
    "gta 5",
];

/// One compatibility statement from a readme.
pub struct ReadmeStatement
{
    pub variants: Vec<String>,
    pub label: String,
}

/// A readme's supported and unsupported GTA San Andreas version statements.
pub struct ReadmeCompatibility
{
    pub supported: Vec<ReadmeStatement>,
    pub unsupported: Vec<ReadmeStatement>,
    pub confidence: f32,
    pub evidence: String,
}

/// A compatibility statement from one readme document: explicit version
/// mentions paired with "requires"/"works with" (supported) or "not
/// compatible"/"do not use" (unsupported). Always unconfirmed and warn-only, so
/// a guess never blocks a run.
pub fn compat_from_readme_text(name: &str, text: &str) -> Option<ReadmeCompatibility>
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
            let range = ReadmeStatement {
                variants: variants.iter().map(|variant| (*variant).to_string()).collect(),
                label: statement.clone(),
            };
            if negative
            {
                unsupported.push(range);
            }
            else
            {
                supported.push(range);
            }
            evidence.push(format!("{name} line {}: {statement}", index.saturating_add(1)));
            if supported.len().saturating_add(unsupported.len()) >= MIN_SUPPORT_STATEMENTS
            {
                break 'lines;
            }
        }
    }
    if supported.is_empty() && unsupported.is_empty()
    {
        return None;
    }
    return Some(ReadmeCompatibility {
        supported,
        unsupported,
        confidence: CONFIDENCE_UNKNOWN,
        evidence: evidence.join("; "),
    });
}

/// Split one readme line into clauses so "requires 1.0 US. Not for Steam."
/// yields a supported 1.0-US statement and a separate Steam statement. A period
/// only ends a clause when whitespace or the end follows, so `1.0.7` survives.
fn clause_list(line: &str) -> Vec<&str>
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
            start = iter.peek().map_or(line.len(), |(next, _)| *next);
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
fn variants_in_line(line: &str) -> Vec<&'static str>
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
fn has_version_token(text: &str, token: &str) -> bool
{
    return text.match_indices(token).any(|(index, _)| {
        let Some((before, rest)) = text.as_bytes().split_at_checked(index) else
        {
            return false;
        };
        let after = rest.strip_prefix(token.as_bytes()).unwrap_or_default();
        let before_digit = before.last().is_some_and(u8::is_ascii_digit);
        let before_dot_digit = matches!(before, [.., digit, b'.'] if digit.is_ascii_digit());
        let after_digit = after.first().is_some_and(u8::is_ascii_digit);
        let after_dot_digit = matches!(after, [b'.', digit, ..] if digit.is_ascii_digit());
        !(before_digit || before_dot_digit || after_digit || after_dot_digit)
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn reads_supported_and_unsupported_versions()
    {
        let compatibility = compat_from_readme_text(
            "readme.txt",
            "This mod requires GTA San Andreas 1.0 US. Do not use with the Steam version.",
        )
        .expect("readme compatibility");
        assert!(compatibility
            .supported
            .iter()
            .any(|range| range.variants == vec!["sa-1.0-us"]));
        assert!(compatibility
            .unsupported
            .iter()
            .any(|range| range.variants == vec!["sa-steam"]));
        assert!(!compatibility
            .unsupported
            .iter()
            .any(|range| range.variants.contains(&"sa-1.0-us".to_string())));
        assert!(compatibility.evidence.contains("readme.txt line 1"));
    }

    #[test]
    fn ignores_other_software_and_games()
    {
        assert!(compat_from_readme_text(
            "readme.txt",
            "Requires .NET 1.0 and GTA San Andreas.",
        )
        .is_none());
        assert!(compat_from_readme_text(
            "readme.txt",
            "Requires GTA IV 1.0.",
        )
        .is_none());
        assert!(compat_from_readme_text(
            "readme.txt",
            "Place the files in the game folder.",
        )
        .is_none());
    }
}
