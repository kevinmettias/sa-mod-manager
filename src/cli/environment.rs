//! `environment`: build, verify, launch and delete a profile's copy-on-write game root.

use crate::prelude::{AppError, BeginSaveSession, build_environment_with_options, CowBuildOptions, CowLaunchReport, create_save_set, delete_environment, DeploymentMode, ensure_environment_vault, environment_status, ForceMode, human_bytes, is_save_set_present, launch_environment, launch_environment_with_pid_hook, LaunchWait, NewSaveSetSource, Path, PathBuf, preflight_save_session, profile_deployment, profile_save_set, read_profile_json, rebuild_environment_with_options, record_session_game_exit, record_session_game_pid, refresh_environment_folder_loader, run_managed_save_session, SaveSessionEnd, SessionPreflight, set_profile_deployment, set_profile_save_set, state_directory, verify_environment};
use super::{usage_error, print_json_report, find_save_roots_for_launch, save_roots_for_command, save_root_sources, OutputMode, Confirmation, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

mod positional;
mod mode;
mod build;
mod inspection;
mod refresh;
mod launch;
mod delete;
#[cfg(test)]
mod launch_tests;

pub(super) use self::positional::EnvironmentPositional;
pub(super) use self::positional::accept_environment_positional;
pub(super) use self::mode::environment_mode_command;
pub(super) use self::build::EnvironmentBuildModes;
pub(super) use self::build::environment_build_command;
pub(super) use self::inspection::environment_status_command;
pub(super) use self::inspection::environment_verify_command;
pub(super) use self::refresh::environment_refresh_command;
pub(super) use self::launch::EnvironmentLaunchSaveSet;
pub(super) use self::launch::EnvironmentLaunchOptions;
pub(super) use self::launch::launch_environment_command;
pub(super) use self::delete::delete_environment_command;

pub(super) fn handle_environment_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| {
            usage_error("environment needs build, status, verify, launch, rebuild, refresh or delete")
        })?;
    let mut profile: Option<String> = None;
    let mut mode_value: Option<String> = None;
    let mut json = false;
    let mut wait = true;
    let mut yes = false;
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut explicit_save_set: Option<String> = None;
    let mut new_save_set: Option<String> = None;
    let mut from_live = false;
    let mut from_empty = false;
    let mut from_set: Option<String> = None;
    let mut save_revision: Option<String> = None;
    let mut shared = false;
    let mut copy_mode = false;
    let mut clone_mode = false;
    let mut hardlink_mode = false;
    let mut hash_links = false;
    let mut force = false;
    let mut expect_recipe: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--recipe" => {
                expect_recipe = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--recipe requires a digest"))?,
                );
            }
            "--no-wait" => wait = false,
            "--yes" => yes = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--copy" => copy_mode = true,
            "--clone" => clone_mode = true,
            "--hardlink" => hardlink_mode = true,
            "--hash-links" => hash_links = true,
            "--force" => force = true,
            "--save-set" =>
            {
                explicit_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-set requires a name"))?,
                );
            }
            "--new-save-set" =>
            {
                new_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--new-save-set requires a name"))?,
                );
            }
            "--from-live" => from_live = true,
            "--from-empty" => from_empty = true,
            "--from-set" =>
            {
                from_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from-set requires a set name"))?,
                );
            }
            "--revision" =>
            {
                save_revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision requires an id"))?,
                );
            }
            "--shared" => shared = true,
            "--save-root" =>
            {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root requires a path"))?,
                ));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                accept_environment_positional(
                    other,
                    EnvironmentPositional {
                        subcommand: &subcommand,
                        profile: &mut profile,
                        mode: &mut mode_value,
                    },
                )?;
            }
        }
    }
    let profile = profile.ok_or_else(|| usage_error("environment needs a profile name"))?;
    let context = EnvironmentCommandContext {
        game_root: &game_root,
        profile: &profile,
        subcommand: &subcommand,
        json,
    };
    return match subcommand.as_str()
    {
        "mode" => environment_mode_command(context, mode_value),
        "delete" =>
        {
            return delete_environment_command(
                &game_root,
                &profile,
                OutputMode::from_json(json),
                Confirmation::from_yes(yes),
            );
        }
        "launch" =>
        {
            return launch_environment_command(EnvironmentLaunchOptions {
                game_root: &game_root,
                profile: &profile,
                json,
                shared,
                wait,
                save: EnvironmentLaunchSaveSet {
                    explicit: explicit_save_set,
                    new: new_save_set,
                    revision: save_revision,
                    roots: &save_roots,
                },
                from_live,
                from_empty,
                from_set,
                accept_live,
                allow_cloud,
            });
        }
        "build" | "rebuild" =>
        {
            return environment_build_command(
                context,
                EnvironmentBuildModes {
                    copy_mode,
                    clone_mode,
                    hardlink_mode,
                    hash_links,
                    force: ForceMode::from_force(force),
                },
            );
        }
        "status" => return environment_status_command(context),
        "verify" => return environment_verify_command(context, expect_recipe),
        "refresh" => return environment_refresh_command(context),
        other => Err(usage_error(&format!(
            "unknown environment subcommand `{other}`; expected build, status, verify, launch, rebuild, refresh or delete"
        ))),
    };
}

/// The fields every `environment` subcommand needs after argument parsing.
pub(super) struct EnvironmentCommandContext<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) profile: &'a str,
    pub(super) subcommand: &'a str,
    pub(super) json: bool,
}
