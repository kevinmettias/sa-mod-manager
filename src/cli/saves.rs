//! `saves`: save files, save sets, save sessions and the runtime bridge.

use crate::prelude::{acquire_run_lock, AppError, begin_save_session, BeginSaveSession, branch_save_set, BranchSaveSet, capture_provider_descriptors, capture_save_set, CaptureOptions, CaptureRequest, create_save_set, diff_save_revisions, DryRun, dump_save, end_save_session, ForceMode, human_bytes, import_save_revision, ImportSaveRevision, ingest_runtime_response, inspect_artifact, inspect_save_file, is_save_set_present, label_save_revision, link_save_artifact, list_save_sets, list_sessions, LiveSaves, NewSaveSetSource, open_save_document, Path, PathBuf, prune_save_objects, prune_save_snapshots, read_active_profile, read_replay_trace, read_save, read_save_set_index, record_current_saves, recover_save_sessions, replay_report, request_runtime_capture, resolve_save_policy, ResolvedSavePolicy, restore_history, restore_save_snapshot, RevisionLabel, runtime_bridge_status, RuntimeCaptureSpec, safe_name, save_history, SaveArtifactKey, SaveArtifactLink, SaveBackupMode, SavePolicyOverrides, SaveRevisionTarget, SaveRootSource, set_profile_save_set, simulate_replay, snapshot_saves, unlink_save_artifact, write_replay_jsonl};
use super::{usage_error, print_json_report, default_game_root_path, game_flag_value, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, OutputMode, PROFILE_FLAG, PROFILE_FLAG_REQUIRES_NAME};

mod inspect;
mod dump;
mod edit;
mod replay;
mod artifact;
mod checked_writing;
mod runtime_bridge;
mod snapshots;
mod policy;
mod roots;
mod sets;
mod session;
mod diff;
mod fields;
mod copy;
mod presets;
mod layout;
mod mark;
mod undo;
mod raw;
mod values;
#[cfg(test)]
mod layout_tests;

pub(super) use self::inspect::handle_save_inspect_command;
pub(super) use self::dump::handle_save_dump_command;
pub(super) use self::edit::handle_save_edit_command;
pub(super) use self::replay::handle_save_replay_command;
pub(super) use self::artifact::handle_save_artifact_command;
pub(super) use self::runtime_bridge::handle_save_runtime_command;
pub(super) use self::snapshots::SaveRestoreCommandOptions;
pub(super) use self::snapshots::restore_saves_command;
pub(super) use self::snapshots::print_saves_history;
pub(super) use self::policy::print_saves_policy;
pub(super) use self::policy::print_saves_discovery;
pub(super) use self::roots::{find_save_roots_for_launch, save_roots_for_command};
pub(super) use self::roots::save_root_sources;
pub(super) use self::sets::handle_save_set_command;
pub(super) use self::session::handle_save_session_command;
use self::diff::handle_save_diff_command;
use self::fields::{handle_save_get_command, handle_save_patch_command};
use self::copy::handle_save_copy_command;
use self::presets::handle_save_preset_command;
use self::layout::handle_save_layout_command;
use self::raw::handle_save_raw_command;

pub(super) fn handle_saves_command(arguments: Vec<String>) -> Result<(), AppError>
{
    // Save sets and managed sessions have their own flag grammar; dispatch them
    // before the legacy save-policy parser so new flags are not rejected.
    if let Some(first) = arguments.first()
    {
        if first == "layout"
        {
            return handle_save_layout_command(arguments.into_iter().skip(1).collect());
        }
        if first == "raw"
        {
            return handle_save_raw_command(arguments.into_iter().skip(1).collect());
        }
        if first == "inspect"
        {
            return handle_save_inspect_command(arguments.into_iter().skip(1).collect());
        }
        if first == "dump"
        {
            return handle_save_dump_command(arguments.into_iter().skip(1).collect());
        }
        if first == "get"
        {
            return handle_save_get_command(arguments.into_iter().skip(1).collect());
        }
        if first == "values"
        {
            return self::values::handle_save_values_command(arguments.into_iter().skip(1).collect());
        }
        if first == "patch"
        {
            return handle_save_patch_command(arguments.into_iter().skip(1).collect());
        }
        if first == "mark"
        {
            return self::mark::handle_save_mark_command(arguments.into_iter().skip(1).collect());
        }
        if first == "undo"
        {
            return self::undo::handle_save_undo_command(arguments.into_iter().skip(1).collect());
        }
        if first == "diff"
        {
            return handle_save_diff_command(arguments.into_iter().skip(1).collect());
        }
        if first == "copy"
        {
            return handle_save_copy_command(arguments.into_iter().skip(1).collect());
        }
        if first == "preset"
        {
            return handle_save_preset_command(arguments.into_iter().skip(1).collect());
        }
        if first == "edit"
        {
            return handle_save_edit_command(arguments.into_iter().skip(1).collect());
        }
        if first == "artifact"
        {
            return handle_save_artifact_command(arguments.into_iter().skip(1).collect());
        }
        if first == "runtime"
        {
            return handle_save_runtime_command(arguments.into_iter().skip(1).collect());
        }
        if first == "replay"
        {
            return handle_save_replay_command(arguments.into_iter().skip(1).collect());
        }
        if first == "set"
        {
            return handle_save_set_command(arguments.into_iter().skip(1).collect());
        }
        if first == "session"
        {
            return handle_save_session_command(arguments.into_iter().skip(1).collect());
        }
    }
    let mut subcommand = "history".to_string();
    let mut game_root = None;
    let mut profile = None;
    let mut overrides = SavePolicyOverrides::default();
    let mut positional = Vec::new();
    let mut force = false;
    let mut from_other_folder = false;
    let mut reason = "manual";
    let mut yes = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--from-other-folder" => from_other_folder = true,
            // The one before it serves too when nothing was saved since.
            "--before-launch" => reason = "launch",
            "--yes" => yes = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile = Some(safe_name(&value));
            }
            "--save-root" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-root requires a path"));
                };
                overrides.save_root = Some(PathBuf::from(value));
            }
            "--save-backup" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-backup requires off|snapshot|prompt"));
                };
                overrides.mode = Some(SaveBackupMode::from_name(&value).ok_or_else(|| {
                    usage_error("--save-backup requires off|snapshot|prompt")
                })?);
            }
            "--save-backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-backup-dir requires a path"));
                };
                overrides.backup_dir = Some(PathBuf::from(value));
            }
            "--save-retention" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-retention requires a count"));
                };
                overrides.retention = Some(value.parse::<usize>().map_err(|err| {
                    usage_error(&format!("--save-retention requires a positive integer: {err}"))
                })?);
            }
            other if other.starts_with("--") => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    if let Some(first) = positional.first()
    {
        subcommand = first.clone();
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let policy = resolve_save_policy(&game_root, &profile, &overrides);
    return match subcommand.as_str()
    {
        "discover" => return print_saves_discovery(&game_root, &profile, &policy),
        "snapshot" => {
            let snapshot = snapshot_saves(&game_root, &profile, &policy, reason)?;
            match snapshot
            {
                Some(snapshot) => println!("snapshot: {}", snapshot.directory),
                None =>
                {
                    // Nothing says where such a game keeps its saves, so "no
                    // save files" would be a guess.
                    let unknown = policy
                        .package_saves
                        .is_none()
                        .then(|| return crate::workspace::package_problems::missing_support_for(&game_root))
                        .flatten()
                        .filter(|_| return policy.save_root.as_ref().is_none());
                    if let Some(problem) = unknown
                    {
                        return Err(AppError::Usage(format!("no save snapshot was made: {problem}")));
                    }
                    println!("snapshot: none (disabled or no save files)");
                }
            }
            return Ok(());
        }
        "history" => return print_saves_history(&game_root),
        "record" => {
            let recorded = record_current_saves(&game_root, &profile, &policy)?;
            println!("recorded {recorded} save(s) for profile {profile}");
            return Ok(());
        }
        "restore" => restore_saves_command(SaveRestoreCommandOptions {
            game_root: &game_root,
            policy: &policy,
            positional: &positional,
            yes,
            force,
            from_other_folder,
        }),

        "prune" => {
            prune_save_snapshots(&policy, &profile)?;
            println!("pruned profile {profile}: {}", policy.backup_dir.display());
            return Ok(());
        }
        "policy" => print_saves_policy(&profile, &policy),

        other => {
            return Err(super::unknown_subcommand::unknown_subcommand("saves", other));
        }
    };
}
