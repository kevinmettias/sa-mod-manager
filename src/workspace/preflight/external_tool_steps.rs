//! External-tool steps: shared targets with no recorded choice, and recorded choices that no longer match.

use super::{PreflightOutcome, ManualStepTargetReport, ManualStepTarget, EVIDENCE_LIMIT, Path, PROBLEM_SAMPLE_LIMIT};

/// Warn about shared external-tool targets that still have no recorded choice;
/// a target resolved with `step-choice` is the user's decision and stays quiet.
pub(super) fn push_shared_step_warning(outcome: &mut PreflightOutcome, report: &ManualStepTargetReport)
{
    let undecided: Vec<&ManualStepTarget> = report
        .targets
        .iter()
        .filter(|target| target.chosen.is_none())
        .collect();
    if !undecided.is_empty()
    {
        let sample: Vec<String> = undecided
            .iter()
            .take(EVIDENCE_LIMIT)
            .map(|target| format!("{} ({})", target.target, target.providers.join(", ")))
            .collect();
        outcome.warnings.push(format!(
            "{} external-tool target(s) are written by more than one mod and no choice is recorded; apply one per target or record it with `step-choice`, or record every undecided target with `step-suggest --apply` (see `conflicts`). Examples: {}",
            undecided.len(),
            sample.join("; ")
        ));
    }
    if !report.unreadable.is_empty()
    {
        outcome.warnings.push(format!(
            "{} external-tool manifest(s) could not be read; their targets are not in the conflict check",
            report.unreadable.len()
        ));
    }
}

/// Recorded `step_choices` that no longer match profile content do nothing;
/// preflight names them so a decision is re-recorded before a run.
pub(super) fn push_stale_step_choice_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
)
{
    let Ok(problems) = super::super::compat::stale_step_choices(game_root, profile_name)
    else
    {
        return;
    };
    if problems.is_empty()
    {
        return;
    }
    let sample: Vec<String> = problems.iter().take(PROBLEM_SAMPLE_LIMIT).cloned().collect();
    outcome.warnings.push(format!(
        "{} recorded step choice(s) no longer match profile content; re-record with `step-choice` or clear with `step-unchoice`. Examples: {}",
        problems.len(),
        sample.join("; ")
    ));
}
