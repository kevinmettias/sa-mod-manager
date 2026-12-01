use crate::prelude::*;

/// One line of a text file and its 1-based line number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct LineAt
{
    pub(crate) line: usize,
    pub(crate) text: String,
}

/// Lines that exist in `left` but nowhere in `right` (first occurrence only),
/// with their line numbers. This is the cheap "what does this file say that
/// the other does not" view: it ignores ordering and repeated lines, which is
/// what a settings-style config comparison needs and keeps the scan linear for
/// large files.
pub(crate) fn lines_unique_to(left: &str, right: &str) -> Vec<LineAt>
{
    return unique_lines(left, right, false);
}

/// Like [`lines_unique_to`] but ignores comment-only lines. Config formats
/// (`alsoft.ini`, `*.cfg`, `.ini`) use `#`, `;` and `//` for prose that does
/// not change behaviour; comparing it would bury the settings that matter.
pub(crate) fn config_lines_unique_to(left: &str, right: &str) -> Vec<LineAt>
{
    return unique_lines(left, right, true);
}

fn is_ignorable_line(line: &str, skip_comments: bool) -> bool
{
    let line = line.trim();
    if line.is_empty()
    {
        return true;
    }
    return skip_comments
        && (line.starts_with('#') || line.starts_with(';') || line.starts_with("//"));
}

fn unique_lines(left: &str, right: &str, skip_comments: bool) -> Vec<LineAt>
{
    let right_lines: BTreeSet<&str> = right
        .lines()
        .map(str::trim)
        .filter(|line| !is_ignorable_line(line, skip_comments))
        .collect();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut unique = Vec::new();
    for (index, line) in left.lines().enumerate()
    {
        let trimmed = line.trim();
        if is_ignorable_line(trimmed, skip_comments)
            || right_lines.contains(trimmed)
            || !seen.insert(trimmed)
        {
            continue;
        }
        unique.push(LineAt {
            line: index + 1,
            text: trimmed.to_string(),
        });
    }
    return unique;
}

/// One changed line from each side, paired by key when both sides carry it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinePair
{
    pub(crate) key: String,
    pub(crate) winner: Option<LineAt>,
    pub(crate) loser: Option<LineAt>,
}

/// Pair changed lines by their key: the text before `=`/`:` when present,
/// otherwise the first whitespace-separated token. Config records (`APC 13000.0
/// ...`) and settings (`format=float32`) then read as "winner overrides this
/// record" instead of two unrelated line numbers a reader must match by eye.
pub(crate) fn pair_lines_by_key(winner: &[LineAt], loser: &[LineAt]) -> Vec<LinePair>
{
    let mut loser_by_key: BTreeMap<String, &LineAt> = BTreeMap::new();
    for line in loser
    {
        loser_by_key.entry(line_key(&line.text)).or_insert(line);
    }
    let winner_keys: BTreeSet<String> =
        winner.iter().map(|line| line_key(&line.text)).collect();
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut pairs = Vec::new();
    for line in winner
    {
        let key = line_key(&line.text);
        let paired = loser_by_key
            .get(&key)
            .filter(|_| !used.contains(&key))
            .map(|other| (*other).clone());
        if paired.is_some()
        {
            used.insert(key.clone());
        }
        pairs.push(LinePair {
            key,
            winner: Some(line.clone()),
            loser: paired,
        });
    }
    for line in loser
    {
        let key = line_key(&line.text);
        if winner_keys.contains(&key)
        {
            continue;
        }
        pairs.push(LinePair {
            key,
            winner: None,
            loser: Some(line.clone()),
        });
    }
    return pairs;
}

fn line_key(text: &str) -> String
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

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn unique_lines_carry_their_line_numbers()
    {
        let winner = "setting=1\nonly_winner=yes\nshared=ok\n";
        let loser = "setting=1\nonly_loser=yes\nshared=ok\n";
        let winner_only = lines_unique_to(winner, loser);
        assert_eq!(winner_only.len(), 1);
        assert_eq!(winner_only[0].line, 2);
        assert_eq!(winner_only[0].text, "only_winner=yes");
        let loser_only = lines_unique_to(loser, winner);
        assert_eq!(loser_only[0].text, "only_loser=yes");
    }

    #[test]
    fn config_diff_ignores_comment_only_lines()
    {
        let winner = "# prose\n[general]\nformat=float32\n; more prose\n";
        let loser = "# different prose\n[general]\nformat=int16\n// note\n";
        let unique = config_lines_unique_to(winner, loser);
        assert_eq!(unique.len(), 1);
        assert_eq!(unique[0].text, "format=float32");
        assert_eq!(unique[0].line, 3);
    }

    #[test]
    fn changed_records_pair_by_their_key()
    {
        let winner = "APC 13000.0 4.5\nAVAN 6500.0 3.6\nNEWCAR 1.0\n";
        let loser = "APC 13000.0 2.5\nAVAN 8000.0 3.0\nOLDCAR 9.0\n";
        let pairs = pair_lines_by_key(&lines_unique_to(winner, loser), &lines_unique_to(loser, winner));
        let apc = pairs
            .iter()
            .find(|pair| pair.key == "APC")
            .expect("APC is one override");
        assert_eq!(apc.winner.as_ref().expect("winner line").line, 1);
        assert_eq!(apc.loser.as_ref().expect("loser line").line, 1);
        let added = pairs
            .iter()
            .find(|pair| pair.key == "NEWCAR")
            .expect("NEWCAR is winner-only");
        assert!(added.loser.is_none());
        let removed = pairs
            .iter()
            .find(|pair| pair.key == "OLDCAR")
            .expect("OLDCAR is loser-only");
        assert!(removed.winner.is_none());
    }

    #[test]
    fn settings_pair_by_the_text_before_the_equals_sign()
    {
        let winner = "format=float32\nenable=yes\n";
        let loser = "format=int16\n";
        let pairs = pair_lines_by_key(
            &config_lines_unique_to(winner, loser),
            &config_lines_unique_to(loser, winner),
        );
        let format = pairs
            .iter()
            .find(|pair| pair.key == "format")
            .expect("format is paired");
        assert!(format.winner.is_some() && format.loser.is_some());
        let enable = pairs
            .iter()
            .find(|pair| pair.key == "enable")
            .expect("enable is winner-only");
        assert!(enable.loser.is_none());
    }

    #[test]
    fn duplicates_report_the_first_line_and_blank_lines_are_ignored()
    {
        let unique = lines_unique_to("a\n\nb\na\n", "b\n");
        assert_eq!(unique, vec![LineAt { line: 1, text: "a".to_string() }]);
    }
}
