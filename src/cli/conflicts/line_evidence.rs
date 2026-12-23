//! The `--lines` limit and the keyed line differences behind text conflicts.

use super::{AppError, usage_error, ConflictDifferenceReport, LineAt, pair_lines_by_key, LinePair};

/// Read `--lines N`: a positive count of line differences printed per target.
pub(in crate::cli) fn parse_line_limit(iter: &mut impl Iterator<Item = String>) -> Result<usize, AppError>
{
    let value = iter
        .next()
        .ok_or_else(|| usage_error("--lines needs a number"))?;
    let parsed = value
        .trim()
        .parse::<usize>()
        .map_err(|err| usage_error(&format!("--lines needs a whole number of line differences: {err}")))?;
    if parsed == 0
    {
        return Err(usage_error("--lines needs a number of at least 1"));
    }
    return Ok(parsed);
}

/// Print the profile-wide line evidence behind text conflicts: one header per
/// target, then each provider's role, comparison and keyed line differences.
pub(in crate::cli) fn print_conflict_differences(report: &ConflictDifferenceReport, line_limit: Option<usize>)
{
    println!("profile: {}", report.profile);
    let cap_note = if report.truncated > 0
    {
        format!(" ({} not shown; raise --limit)", report.truncated)
    }
    else
    {
        String::new()
    };
    println!(
        "{} file conflict(s); {} with line-level differences; {} byte-identical (providers ship the same file); {} protected (a run never copies them); {} documentation-only; {} undecided (conflicting winner claims); {} without line review (binary or unreadable copies){cap_note}",
        report.conflicts,
        report.with_differences,
        report.identical,
        report.protected,
        report.documentation,
        report.undecided.len(),
        report.without_line_review
    );
    for entry in &report.undecided
    {
        println!(
            "  {} (providers: {}) undecided by winner claims: {}; no mod would copy it",
            entry.target,
            entry.providers.join(", "),
            entry.claims.join(", ")
        );
    }
    for entry in &report.entries
    {
        println!(
            "{} winner={} (providers: {})",
            entry.target,
            entry.winner,
            entry.providers.join(", ")
        );
        for difference in &entry.differences
        {
            let source = difference
                .source
                .as_deref()
                .unwrap_or("(source not found)");
            println!(
                "  [{}] {} ({}) {source}",
                difference.role, difference.mod_id, difference.comparison
            );
            print_line_differences(&difference.winner_lines, &difference.loser_lines, line_limit);
            let no_keyed_lines = difference.comparison == "text"
                && difference.winner_lines.is_empty()
                && difference.loser_lines.is_empty();
            if no_keyed_lines
            {
                println!("    (no setting lines differ; comments, blank lines or ordering only)");
            }
        }
    }
    for proposal in &report.semantic_merges
    {
        println!(
            "  semantic merge for {} by plugin {} ({} byte(s), sha256 {})",
            proposal.target,
            proposal.plugin,
            proposal.merged_bytes,
            proposal.merged_sha256
        );
        for note in &proposal.notes
        {
            println!("    {note}");
        }
    }
}

/// Print keyed line differences: a record on both sides reads as one override
/// with both line numbers; one-sided lines are labelled as added or omitted.
/// `line_limit` caps the pairs printed per provider comparison (the JSON report
/// stays complete) and says how many were left out.
pub(in crate::cli) fn print_line_differences(
    winner_lines: &[LineAt],
    loser_lines: &[LineAt],
    line_limit: Option<usize>,
)
{
    let pairs = pair_lines_by_key(winner_lines, loser_lines);
    let shown = line_limit.map_or(pairs.len(), |limit| limit.min(pairs.len()));
    for pair in pairs.iter().take(shown)
    {
        print_line_pair(pair);
    }
    let hidden = pairs.len().saturating_sub(shown);
    if hidden > 0
    {
        println!("    ... {hidden} more difference(s); raise --lines or use --json");
    }
}

pub(in crate::cli) fn print_line_pair(pair: &LinePair)
{
    match (&pair.winner, &pair.loser)
    {
        (Some(winner), Some(loser)) =>
        {
            println!(
                "    override `{}`: winner L{}: {}",
                pair.key, winner.line, winner.text
            );
            println!("                      loser  L{}: {}", loser.line, loser.text);
        }
        (Some(winner), None) => {
            println!("    winner adds L{}: {}", winner.line, winner.text);
        }
        (None, Some(loser)) => {
            println!(
                "    loser only L{} (not in the winner): {}",
                loser.line, loser.text
            );
        }
        (None, None) =>
        {}
    }
}
