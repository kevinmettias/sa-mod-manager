//! `saves set`: save sets, their revisions, links and bindings.

use super::{AppError, capture_provider_descriptors, print_json_report, list_save_sets, OutputMode, read_save_set_index, human_bytes, usage_error, save_roots_for_command, save_root_sources, NewSaveSetSource, create_save_set, link_save_artifact, SaveRevisionTarget, SaveArtifactLink, unlink_save_artifact, SaveArtifactKey, is_save_set_present, set_profile_save_set, safe_name, diff_save_revisions, import_save_revision, ImportSaveRevision, prune_save_objects, DryRun, label_save_revision, RevisionLabel, capture_save_set, CaptureRequest, CaptureOptions, branch_save_set, BranchSaveSet, PathBuf, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PROFILE_FLAG, PROFILE_FLAG_REQUIRES_NAME};

mod listing;
mod create;
mod links;
mod diff;
mod import;
mod revisions;

pub(in crate::cli) use self::listing::save_set_providers;
pub(in crate::cli) use self::listing::save_set_list;
pub(in crate::cli) use self::listing::show_save_set;
pub(in crate::cli) use self::create::save_set_create;
pub(in crate::cli) use self::links::save_set_link;
pub(in crate::cli) use self::links::save_set_unlink;
pub(in crate::cli) use self::links::save_set_bind;
pub(in crate::cli) use self::diff::save_set_diff;
pub(in crate::cli) use self::import::save_set_import;
pub(in crate::cli) use self::revisions::save_set_gc;
pub(in crate::cli) use self::revisions::save_set_label;
pub(in crate::cli) use self::revisions::save_set_capture;
pub(in crate::cli) use self::revisions::save_set_branch;

/// Argument-count and index vocabulary for the save-set verbs.
pub(in crate::cli) const TWO_ARGUMENTS: usize = 2;

pub(in crate::cli) const THREE_ARGUMENTS: usize = 3;

pub(in crate::cli) const THIRD_ARGUMENT_INDEX: usize = 2;

/// The parsed options one save-set subcommand runs on.
pub(in crate::cli) struct SaveSetCommandOptions
{
    pub(in crate::cli) profile: Option<String>,
    pub(in crate::cli) save_roots: Vec<PathBuf>,
    pub(in crate::cli) description: Option<String>,
    pub(in crate::cli) label_text: Option<String>,
    pub(in crate::cli) tags: Vec<String>,
    pub(in crate::cli) capture_provider: Option<String>,
    pub(in crate::cli) capture_format: Option<String>,
    pub(in crate::cli) artifact_path: Option<PathBuf>,
    pub(in crate::cli) from_set: Option<String>,
    pub(in crate::cli) revision: Option<String>,
    pub(in crate::cli) positional: Vec<String>,
    pub(in crate::cli) game_root: PathBuf,
    pub(in crate::cli) json: bool,
    pub(in crate::cli) reason: String,
    pub(in crate::cli) from_live: bool,
    pub(in crate::cli) empty: bool,
    pub(in crate::cli) clear: bool,
    pub(in crate::cli) dry_run: bool,
}

pub(in crate::cli) fn handle_save_set_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves set needs a subcommand"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut profile: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut description: Option<String> = None;
    let mut reason = "manual capture".to_string();
    let mut label_text: Option<String> = None;
    let mut tags: Vec<String> = Vec::new();
    let mut capture_provider: Option<String> = None;
    let mut capture_format: Option<String> = None;
    let mut artifact_path: Option<PathBuf> = None;
    let mut from_set: Option<String> = None;
    let mut revision: Option<String> = None;
    let mut from_live = false;
    let mut empty = false;
    let mut clear = false;
    let mut dry_run = false;
    let mut positional: Vec<String> = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--from-live" => from_live = true,
            "--empty" => empty = true,
            "--clear" => clear = true,
            "--dry-run" => dry_run = true,
            "--description" => {
                description = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--description needs text"))?,
                );
            }
            "--reason" => {
                reason = iter
                    .next()
                    .ok_or_else(|| usage_error("--reason needs text"))?;
            }
            "--label" => {
                label_text = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--label needs text"))?,
                );
            }
            "--tag" => {
                tags.push(
                    iter.next()
                        .ok_or_else(|| usage_error("--tag needs text"))?,
                );
            }
            "--provider" => {
                capture_provider = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--provider needs a name"))?,
                );
            }
            "--format" => {
                capture_format = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--format needs a name"))?,
                );
            }
            "--artifact" => {
                artifact_path = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--artifact needs a path"))?,
                ));
            }
            "--from-set" => {
                from_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from-set needs a save-set name"))?,
                );
            }
            "--revision" => {
                revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision needs an id"))?,
                );
            }
            "--save-root" => {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root needs a path"))?,
                ));
            }
            GAME_FLAG => {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            PROFILE_FLAG => {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?,
                ));
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.to_string()),
        }
    }
    // Only gc previews. Every other subcommand took the flag and ignored it,
    // so a "dry run" created, imported or captured for real.
    if dry_run && subcommand != "gc"
    {
        return Err(AppError::CommandLine(format!(
            "saves set {subcommand} has no --dry-run; only `saves set gc` previews"
        )));
    }
    return match subcommand.as_str()
    {
        "providers" => save_set_providers(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "list" => save_set_list(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "create" => save_set_create(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "show" => {
            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set show needs a name"))?;
            return show_save_set(&game_root, name, OutputMode::from_json(json));
        }
        "link" => save_set_link(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "unlink" => save_set_unlink(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "diff" => save_set_diff(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "import" => save_set_import(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "gc" => save_set_gc(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "label" => save_set_label(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "capture" => save_set_capture(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "branch" => save_set_branch(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "activate" => {
            let Some([set, revision_id]) = positional.as_array::<2>() else {
                return Err(usage_error("saves set activate needs <set> <revision>"));
            };
            // A session's journal names the revision it began from; switching
            // under it would leave its end capturing against another line.
            if let Some(open) = crate::prelude::active_session(&game_root)
            {
                return Err(usage_error(&format!(
                    "a managed save session is open (`{}`); end or recover it before changing the active revision",
                    open.session_id
                )));
            }
            let activated = crate::prelude::activate_save_revision(&SaveRevisionTarget {
                game_root: &game_root,
                set,
                revision_id,
            })?;
            if json
            {
                print_json_report(&activated)?;
                return Ok(());
            }
            println!("save set {set}: active revision {}", activated.id);
            println!("its next session begins from it");
            return Ok(());
        }

        "bind" => save_set_bind(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "unbind" => {
            if clear || positional.len() == 1
            {
                let name = positional
                    .first()
                    .ok_or_else(|| usage_error("saves set unbind needs a profile"))?;
                set_profile_save_set(&game_root, &safe_name(name), None)?;
                println!("{name} no longer binds a save set");
                return Ok(());
            }
            Err(usage_error("saves set unbind takes one profile"))
        }
        other => Err(usage_error(&format!(
            "unknown saves set subcommand `{other}`; expected list, create, show, capture, import, branch, label, bind, unbind, or gc"
        ))),
    };
}
