//! Shared non-file conflicts load order does not decide, and the recorded provider-decision suffix.

use super::{CrossKindCollision, BootstrapCollision, CROSS_KIND_ROWS_SHOWN};

/// Shared non-file conflicts printed by the `conflicts` command: a file both
/// copied and written by an external step, and runtime/bootstrap files more
/// than one mod provides. Neither is decided by load order.
pub(crate) fn print_shared_non_file_conflicts(
    cross_kind: &[CrossKindCollision],
    bootstrap: &[BootstrapCollision],
)
{
    if !cross_kind.is_empty()
    {
        println!(
            "{} file(s) are both copied by a mod and written by another mod's external-tool step (the step overwrites the copy; apply one):",
            cross_kind.len()
        );
        for collision in cross_kind.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
        if cross_kind.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                cross_kind.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
    if !bootstrap.is_empty()
    {
        println!(
            "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy these; install one provider's layer by hand):",
            bootstrap.len()
        );
        for collision in bootstrap.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
        if bootstrap.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                bootstrap.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
}

/// ` [apply: X]` for a recorded provider decision, empty otherwise.
pub(in crate::cli) fn apply_suffix(chosen: Option<&str>) -> String
{
    return chosen
        .map(|chosen| format!(" [apply: {chosen}]"))
        .unwrap_or_default();
}
