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
    fn duplicates_report_the_first_line_and_blank_lines_are_ignored()
    {
        let unique = lines_unique_to("a\n\nb\na\n", "b\n");
        assert_eq!(unique, vec![LineAt { line: 1, text: "a".to_string() }]);
    }
}
