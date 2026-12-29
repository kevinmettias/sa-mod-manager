//! The conflict gate item: file conflicts, undecided external-tool targets, copy/step collisions and shadowed packages.

use crate::prelude::{
    AppError, Path,
    collect_cross_kind_collisions, collect_profile_conflict_report,
    suggest_step_choices,
};
use super::{capped_evidence, GateItem, EVIDENCE_LIMIT, GateStatus};

/// One line per undecided external-tool target: who can write it and which
/// provider the current load order would pick, so the rung carries the decision
/// rather than only its count.
/// One line per file a copy and an external-tool step both claim: the copy
/// lands first and the step overwrites it, so the owner must apply one.
pub(super) fn cross_kind_evidence(
    collisions: &[crate::workspace::compat::CrossKindCollision],
    limit: usize,
) -> Vec<String>
{
    return capped_evidence(
        collisions
            .iter()
            .map(|collision| {
                format!(
                    "{} (copied: {}; step: {})",
                    collision.target,
                    collision.copies.join(", "),
                    collision.steps.join(", ")
                )
            })
            .collect(),
        limit,
        "copy/step collision(s); run `conflicts` for the full list",
    );
}

pub(super) fn step_suggestion_evidence(
    suggestions: &[crate::workspace::compat::StepSuggestion],
    limit: usize,
) -> Vec<String>
{
    return capped_evidence(
        suggestions
            .iter()
            .map(|suggestion| {
                format!(
                    "{} (providers: {}) — suggested: {}",
                    suggestion.target,
                    suggestion.providers.join(", "),
                    suggestion.suggested
                )
            })
            .collect(),
        limit,
        "undecided external-tool target(s); run `step-suggest` for the full list",
    );
}

pub(super) fn collect_conflict_item(
    game_root: &Path,
    profile_name: &str,
    items: &mut Vec<GateItem>,
) -> Result<(), AppError>
{
    let report = collect_profile_conflict_report(game_root, profile_name)?;
    // External-tool steps write inside archives, so a profile can have no file
    // conflicts while a hundred declared targets are still undecided; the gate
    // must not call that resolved, and it names the targets and the decision
    // command rather than only a count.
    let steps = suggest_step_choices(game_root, profile_name)?;
    let cross_kind = collect_cross_kind_collisions(game_root, profile_name)?;
    // A shared target a run never copies (the game executable, a loader proxy,
    // save data) or a documentation-only file is not an unresolved overwrite:
    // neither holds the gate at attention on its own, but both stay named in
    // the detail so nothing disappears silently.
    let copyable: Vec<&crate::workspace::compat::ProfileConflict> = report
        .conflicts
        .iter()
        .filter(|conflict| conflict.protected.is_none() && !conflict.documentation)
        .collect();
    let protected = report
        .conflicts
        .iter()
        .filter(|conflict| conflict.protected.is_some())
        .count();
    let documentation = report
        .conflicts
        .iter()
        .filter(|conflict| conflict.documentation)
        .count();
    let mut detail = if protected == 0 && documentation == 0
    {
        format!("{} conflicting target(s)", copyable.len())
    }
    else
    {
        format!(
            "{} conflicting target(s), {protected} protected, {documentation} documentation-only",
            copyable.len()
        )
    };
    if steps.shared > 0
    {
        detail.push_str(&format!(
            "; {} shared external-tool target(s), {} undecided",
            steps.shared, steps.undecided
        ));
    }
    detail.push_str("; `conflicts --diff` explains the reviewed ones");
    let files_need_review = !copyable.is_empty();
    let steps_need_review = steps.undecided > 0;
    let cross_need_review = !cross_kind.is_empty();
    let needs_review = files_need_review || steps_need_review || cross_need_review;
    if steps_need_review
    {
        detail.push_str(&format!(
            "; record each with `step-choice` or accept all with `step-suggest {profile_name} --apply`"
        ));
    }
    if !report.shadowed.is_empty()
    {
        detail.push_str(&format!(
            "; {} package(s) install no copyable file",
            report.shadowed.len()
        ));
    }
    if !cross_kind.is_empty()
    {
        detail.push_str(&format!(
            "; {} copy/step collision(s) (the step overwrites the copy)",
            cross_kind.len()
        ));
    }
    let mut evidence = capped_evidence(
        copyable
            .iter()
            .map(|conflict| conflict.target.clone())
            .collect(),
        EVIDENCE_LIMIT,
        "conflicting target(s); run `conflicts` for the full list",
    );
    let step_suggestion_evidence_value = step_suggestion_evidence(&steps.suggestions, EVIDENCE_LIMIT);
    evidence.extend(step_suggestion_evidence_value);
    let cross_kind_evidence_value = cross_kind_evidence(&cross_kind, EVIDENCE_LIMIT);
    evidence.extend(cross_kind_evidence_value);
    let capped_evidence_value = capped_evidence(
        report
            .shadowed
            .iter()
            .map(|shadowed| {
                format!(
                    "{} installs nothing: {} target(s), {} wins {}",
                    shadowed.mod_id, shadowed.provided, shadowed.winner, shadowed.won_by_winner
                )
            })
            .collect(),
        EVIDENCE_LIMIT,
        "shadowed package(s); run `conflicts --by-mod` for the full list",
    );
    evidence.extend(capped_evidence_value);
    items.push(GateItem {
        id: "conflicts".to_string(),
        title: "Mods that change the same thing are looked at".to_string(),
        status: if needs_review
        {
            GateStatus::Attention
        }
        else
        {
            GateStatus::Ok
        },
        detail,
        evidence,
    });
    return Ok(());
}
