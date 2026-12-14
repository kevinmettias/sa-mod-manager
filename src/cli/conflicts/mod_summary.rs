//! Per-mod wins and losses across the profile's conflicting files.

use super::{ModConflictReport, apply_suffix};

pub(in crate::cli) const CROSS_KIND_ROWS_SHOWN: usize = 20;

/// Per-mod wins and losses across the profile's conflicting files, ordered by
/// who loses most, then the winner/loser pairs those losses come from.
pub(in crate::cli) fn print_mod_conflict_summary(profile: &str, report: &ModConflictReport)
{
    println!("profile: {profile}");
    if report.mods.is_empty()
    {
        println!("no file conflicts in this profile");
    }
    else
    {
        println!(
            "{} mod(s) share file targets (wins = this mod's copy lands; losses = another mod's copy lands; `conflicts --diff` separates byte-identical copies):",
            report.mods.len()
        );
    }
    for entry in &report.mods
    {
        let undecided = if entry.undecided > 0
        {
            format!(", {} undecided", entry.undecided)
        }
        else
        {
            String::new()
        };
        println!(
            "  {}: wins {}, loses {}{undecided}",
            entry.mod_id, entry.wins, entry.losses
        );
    }
    if !report.shadowed.is_empty()
    {
        println!(
            "{} mod(s) install no copyable file (every target they provide is won by another mod):",
            report.shadowed.len()
        );
        for shadowed in &report.shadowed
        {
            println!(
                "  {}: {} target(s), {} wins {}",
                shadowed.mod_id, shadowed.provided, shadowed.winner, shadowed.won_by_winner
            );
        }
    }
    if !report.pairs.is_empty()
    {
        println!(
            "{} mod-vs-mod pair(s) set which copy lands (swap the pair to flip the landing; `--diff` shows which copies actually differ):",
            report.pairs.len()
        );
        for pair in &report.pairs
        {
            println!(
                "  {} lands over {} for {} shared file(s)",
                pair.winner, pair.loser, pair.files
            );
        }
    }
    if report.steps.shared > 0
    {
        println!(
            "{} shared external-tool target(s): {} decided, {} undecided (apply one per target; `step-suggest --apply` records the load-order default):",
            report.steps.shared, report.steps.decided, report.steps.undecided
        );
        for provider in &report.steps.suggested_providers
        {
            println!(
                "  {} would be applied for {} undecided target(s)",
                provider.mod_id, provider.targets
            );
        }
    }
    if !report.cross_kind.is_empty()
    {
        println!(
            "{} file(s) are both copied by a mod and written by another mod's external-tool step (the step overwrites the copy; apply one):",
            report.cross_kind.len()
        );
        for collision in report.cross_kind.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
        if report.cross_kind.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                report.cross_kind.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
    if !report.bootstrap.is_empty()
    {
        println!(
            "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy them; install one provider):",
            report.bootstrap.len()
        );
        for collision in report.bootstrap.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
    }
}
