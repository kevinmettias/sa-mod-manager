//! Launching the selected profile: native runs and their pending-run cleanup, managed save sessions, the VFS provider, the copy-on-write environment and the Steam launch prompt.

use super::{log_warn, launch_external_tool_from_arguments, PathBuf, DeploymentMode, CowBuildOptions, ForceMode, rebuild_environment_with_options, build_environment_with_options, launch_environment, LaunchWait, set_active_profile, AppError, profile_launch_settings, profile_online_policy, online_launch_gate, profile_variant, profile_launch_executable, game_executable_path_for_launch, acquire_run_lock, Path, BTreeMap, RunLock, materialize_profile_for_run_preflighted_with_force, Activation, rollback_journal, ErrorContext, resolve_save_policy, SavePolicyOverrides, snapshot_saves, unix_now, launch_game_executable_with_launcher, GameLaunch, txid_from_journal, RunOutcome, RUN_RESULT_LAUNCH_FAILED, write_run_outcome, state_directory, Executable, write_executables, Instant, ExitStatus, Duration, RUN_RESULT_SUCCESS, RUN_RESULT_GAME_ERROR, fs, write_text_atomic, read_capped, rollback_journal_with_options, RollbackOptions, OsStr, safe_name, discover_save_root_for_adapter, is_save_set_present, default_vault_name, set_profile_save_set, SaveRootSource, NewSaveSetSource, create_save_set, preflight_save_session, SessionPreflight, update_user_config, prepare_environment_for_launch, run_managed_save_session, BeginSaveSession, launch_environment_with_pid_hook, record_session_game_pid, record_session_game_exit, VfsLaunchReport, vfs_provider_status, launch_profile_via_vfs, VfsLaunchOptions, CowVerifyReport, environment_status, CowBuildProgress, rebuild_environment_with_options_and_progress, build_environment_with_options_and_progress, CowBuildReport, human_bytes, verify_environment, profile_deployment, set_profile_deployment, CowLaunchReport, delete_environment, SteamInterceptRequest, install_steam_intercept, remove_steam_intercept, status_steam_intercept};

mod native;
mod tool_executables;
mod pending_runs;
mod pending_run_records;
mod managed_request;
mod managed_session;
mod vfs;
mod environment;
mod steam_prompt;

pub(super) use self::native::{materialize_and_launch_profile, LaunchProfileRequest};
#[cfg(test)]
pub(super) use self::native::launch_arguments_after_run;
pub(super) use self::pending_run_records::{remember_pending_run, mark_pending_run_handed_off, cleanup_journal_for_game_root, load_pending_run_records, is_pending_run_match_for_current_session, forget_pending_run, is_running_pending_run_process, pending_record_path};
pub(super) use self::managed_request::ManagedLaunchTarget;
pub(crate) use self::managed_request::VaultStart;
pub(super) use self::managed_session::ManagedLaunchPlan;
#[cfg(test)]
pub(super) use self::managed_session::run_native_session_launch;

pub(super) const MILLISECONDS_PER_SECOND: u64 = 1000;
