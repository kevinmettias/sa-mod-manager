//! Pairs changed lines from the winning and losing file by their section and key, refusing keys that repeat.

use super::{LineAt, BTreeMap, BTreeSet, section_header_name};

/// Pair changed lines by their key: the text before `=`/`:` when present,
/// otherwise the first whitespace-separated token. A line inside an INI section
/// pairs only with the same key in the same section. Config records (`APC
/// 13000.0 ...`) and settings (`format=float32`) then read as "winner overrides
/// this record" instead of two unrelated line numbers a reader must match by
/// eye.
pub(crate) fn pair_lines_by_key(winner: &[LineAt], loser: &[LineAt]) -> Vec<LinePair>
{
    // Only an unambiguous key pairs. Token tables such as timecyc.dat repeat
    // their first token ten times, and pairing the first winner line with the
    // first loser line of that token invents an override between unrelated
    // records; repeated keys are reported one-sided instead.
    let mut winner_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut loser_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut loser_by_key: BTreeMap<String, &LineAt> = BTreeMap::new();
    for line in winner
    {
        winner_counts
            .entry(pair_identity(line))
            .and_modify(|count| *count = count.saturating_add(1))
            .or_insert(1);
    }
    for line in loser
    {
        let identity = pair_identity(line);
        loser_counts
            .entry(identity.clone())
            .and_modify(|count| *count = count.saturating_add(1))
            .or_insert(1);
        loser_by_key.entry(identity).or_insert(line);
    }
    let unambiguous = |identity: &str| {
        winner_counts.get(identity) == Some(&1) && loser_counts.get(identity) == Some(&1)
    };
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut pairs = Vec::new();
    for line in winner
    {
        let key = pair_identity(line);
        let paired = if unambiguous(&key) && !line.ambiguous_key
        {
            loser_by_key
                .get(&key)
                .filter(|other| !other.ambiguous_key)
                .map(|other| (*other).clone())
        }
        else
        {
            None
        };
        if paired.is_some()
        {
            used.insert(key);
        }
        pairs.push(LinePair {
            key: pair_display(line),
            winner: Some(line.clone()),
            loser: paired,
        });
    }
    for line in loser
    {
        if used.contains(&pair_identity(line))
        {
            continue;
        }
        pairs.push(LinePair {
            key: pair_display(line),
            winner: None,
            loser: Some(line.clone()),
        });
    }
    return pairs;
}

/// A changed line's identity for pairing: `Section/Key` when the line sits in
/// an INI section, the bare key otherwise. Sections and keys compare
/// case-insensitively (INI semantics); the display label keeps the file's own
/// spelling.
pub(super) fn pair_identity(line: &LineAt) -> String
{
    return pair_key(line.section.as_deref(), &line.text);
}

pub(super) fn pair_display(line: &LineAt) -> String
{
    let key = line_key(&line.text);
    return match &line.section
    {
        Some(section) => format!("{section}/{key}"),
        None => key,
    };
}

/// One changed line from each side, paired by key when both sides carry it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinePair
{
    pub(crate) key: String,
    pub(crate) winner: Option<LineAt>,
    pub(crate) loser: Option<LineAt>,
}

pub(super) fn pair_key(section: Option<&str>, text: &str) -> String
{
    let key = line_key(text).to_ascii_lowercase();
    return match section
    {
        Some(section) => format!("{}/{key}", section.to_ascii_lowercase()),
        None => key,
    };
}

/// How often each pairing key occurs in a whole document, so a key repeated in
/// the source (timecyc rows share their first token) is never paired by guess.
pub(super) fn pair_key_counts(text: &str) -> BTreeMap<String, usize>
{
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut section: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(name) = section_header_name(trimmed)
        {
            section = Some(name.to_string());
            continue;
        }
        if trimmed.is_empty()
        {
            continue;
        }
        let key = pair_key(section.as_deref(), trimmed);
        counts
            .entry(key)
            .and_modify(|count| *count = count.saturating_add(1))
            .or_insert(1);
    }
    return counts;
}

pub(super) fn line_key(text: &str) -> String
{
    let trimmed = text.trim();
    for separator in ['=', ':']
    {
        if let Some((key, _)) = trimmed.split_once(separator)
        {
            let key = key.trim();
            if !key.is_empty()
            {
                return key.to_string();
            }
        }
    }
    return trimmed
        .split_whitespace()
        .next()
        .unwrap_or(trimmed)
        .to_string();
}
