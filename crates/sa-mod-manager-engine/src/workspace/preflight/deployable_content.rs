//! What an enabled mod deploys: manual steps inside unselected options, and the warnings for a mod that installs nothing.

use super::{PreflightOutcome, ModConfigJson, EVIDENCE_LIMIT, normalize_path, ManualPayload, BTreeSet};

/// An enabled mod with nothing a run can deploy is invisible: no roots and no
/// manual step. When its content sits under option folders, the missing
/// selection is the fix, so name the choices and the re-import command.
pub(super) fn push_no_content_warning(outcome: &mut PreflightOutcome, config: &ModConfigJson)
{
    if config.available_options.is_empty()
    {
        outcome.warnings.push(format!(
            "{} is enabled but has no install roots or manual steps; a run would copy nothing (see `mod info {}`)",
            config.id, config.id
        ));
        return;
    }
    let listed: Vec<String> = config
        .available_options
        .iter()
        .take(EVIDENCE_LIMIT)
        .map(|option| format!("\"{option}\""))
        .collect();
    let hidden = config.available_options.len().saturating_sub(listed.len());
    let suffix = if hidden > 0
    {
        format!(", … {hidden} more")
    }
    else
    {
        String::new()
    };
    let sample = format!("{}{suffix}", listed.join(", "));
    outcome.warnings.push(format!(
        "{} is enabled but installs nothing: all of its content is under option folders and none is selected. Select one with `option {} <option> on` (choices: {}), or re-import {} with --include <option> (or --all-options)",
        config.id, config.id, sample, config.package.display()
    ));
}

/// A mod whose whole payload is manual steps copies nothing in a run. The
/// "needs N manual step(s)" note reads as a side task; for this mod it is
/// everything, so an enabled profile entry is otherwise a silent no-op. An
/// approval recorded before approvals required a root does not change that,
/// so the warning says so when one is present.
pub(super) fn push_manual_only_warning(outcome: &mut PreflightOutcome, config: &ModConfigJson, steps: usize)
{
    let approval = if config.review == Some(crate::model::ReviewState::Approved)
    {
        " Its approval does not make it install anything."
    }
    else
    {
        ""
    };
    outcome.warnings.push(format!(
        "{} is enabled but installs nothing: it has no install roots, and its {steps} manual step(s) are all of its content, done outside the manager or not at all.{approval} (see `mod info {}`)",
        config.id, config.id
    ));
}

/// A qualifier for the manual-step warning: the number includes steps that are
/// alternatives (one installer per choice, F56 groups) or that live inside
/// option folders and apply only when that option is included.
pub(super) fn manual_step_alternative_note(config: &ModConfigJson) -> String
{
    let has_choice_groups = config
        .manual_payloads
        .iter()
        .any(|payload| payload.choice_group.is_some());
    let inside_options = config.manual_payloads.iter().any(|payload| {
        let path = normalize_path(&payload.path).to_ascii_lowercase();
        config.available_options.iter().any(|option| {
            let option = normalize_path(option).to_ascii_lowercase();
            !option.is_empty() && is_path_option_match(&path, &option)
        })
    });
    return match (has_choice_groups, inside_options)
    {
        (true, true) => {
            "; alternative installers (apply one per choice) and option-folder steps (apply only when included)"
                .to_string()
        }
        (true, false) => "; alternative installers — apply one per choice".to_string(),
        (false, true) => {
            "; option-folder steps apply only when that option is included".to_string()
        }
        (false, false) => String::new(),
    };
}

pub(super) fn is_path_option_match(path: &str, option: &str) -> bool
{
    return path == option || path.starts_with(&format!("{option}/"));
}

pub(super) fn is_payload_inside_unselected_option(config: &ModConfigJson, payload: &ManualPayload) -> bool
{
    let path = normalize_path(&payload.path).to_ascii_lowercase();
    let selected: BTreeSet<String> = config
        .included_options
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .collect();
    return config.available_options.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        !option.is_empty() && !selected.contains(&option) && is_path_option_match(&path, &option)
    });
}
