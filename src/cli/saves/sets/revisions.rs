//! `saves set capture|branch|label|gc`: record, branch, label and prune revisions.

use super::{SaveSetCommandOptions, AppError, usage_error, prune_save_objects, DryRun, print_json_report, TWO_ARGUMENTS, label_save_revision, SaveRevisionTarget, RevisionLabel, save_roots_for_command, save_root_sources, capture_save_set, CaptureRequest, CaptureOptions, THREE_ARGUMENTS, branch_save_set, BranchSaveSet, THIRD_ARGUMENT_INDEX};

/// One `saves set gc` invocation.
pub(in crate::cli) fn save_set_gc(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let dry_run = options.dry_run;

            if !positional.is_empty()
            {
                return Err(usage_error("saves set gc takes no arguments"));
            }
            let report = prune_save_objects(&game_root, DryRun::from_dry_run(dry_run))?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "save objects: {} total, {} byte(s) unreferenced, {} removed; orphan revision \
                 directories removed: {}{}",
                report.objects,
                report.bytes,
                report.removed,
                report.orphan_revisions,
                if report.dry_run { " (dry run)" } else { "" }
            );
            return Ok(());

}

/// One `saves set label` invocation.
pub(in crate::cli) fn save_set_label(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let label_text = options.label_text;
    let tags = options.tags;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let clear = options.clear;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set label needs <set> <revision>",
                ));
            }
            let updated = label_save_revision(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &RevisionLabel {
                    label: label_text.as_deref(),
                    tags: &tags,
                    clear,
                },
            )?;
            if json
            {
                print_json_report(&updated)?;
                return Ok(());
            }
            println!(
                "{}: label {}{}",
                updated.id,
                updated.label.as_deref().unwrap_or("(none)"),
                if updated.tags.is_empty()
                {
                    String::new()
                }
                else
                {
                    format!(" [{}]", updated.tags.join(", "))
                }
            );
            return Ok(());

}

/// One `saves set capture` invocation.
pub(in crate::cli) fn save_set_capture(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let save_roots = options.save_roots;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let reason = options.reason;

            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set capture needs a name"))?;
            let (roots, _adapter, _profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let captured = capture_save_set(CaptureRequest {
                game_root: &game_root,
                name,
                roots: &sources,
                reason: &reason,
                source: "live",
                make_active: true,
                options: CaptureOptions::default(),
            })?;
            if json
            {
                print_json_report(&captured)?;
                return Ok(());
            }
            println!(
                "captured {} ({} file(s))",
                captured.id, captured.file_count
            );
            return Ok(());

}

/// One `saves set branch` invocation.
pub(in crate::cli) fn save_set_branch(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let description = options.description;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != THREE_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set branch needs <set> <revision> <new-name>",
                ));
            }
            let branched = branch_save_set(BranchSaveSet {
                game_root: &game_root,
                from: &positional[0],
                revision: &positional[1],
                new_name: &positional[THIRD_ARGUMENT_INDEX],
                description: description.as_deref(),
            })?;
            if json
            {
                print_json_report(&branched)?;
                return Ok(());
            }
            println!("branched into save set {}", branched.name);
            return Ok(());

}
