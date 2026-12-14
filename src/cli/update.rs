//! `update`: check, detect, confirm, plan, apply and roll back mod updates.

use crate::prelude::{AppError, apply_update_plan, begin_operation_execution, BTreeMap, BTreeSet, build_update_plan, check_updates_matching, clear_nexus_api_key, confirm_mod_update_source, detect_update_sources, DryRun, ExecutionRecord, finish_operation_execution, fs, human_bytes, io, list_update_batches, log_warn, ModUpdatePolicy, ModUpdateSource, nexus_api_key, Path, PathBuf, provider_descriptors, prune_update_state, read_active_profile, read_mod_config_json, read_update_cache, record_operation_verification, Redeployment, require_authorized_rollback, require_authorized_update, rollback_update_batch, safe_name, set_mod_update_policy, set_mod_update_source, set_nexus_api_key, state_directory, UpdateApplyProgress, UpdateApplyRequest, UpdateCheckItem, UpdatePlan, UpdatePlanRequest, VerificationRecord, write_update_plan};
use super::{usage_error, print_json_report, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

mod providers;
mod auth;
mod check;
mod detect;
mod confirm;
mod source;
mod plan;
mod progress;
mod apply_all;
mod apply;
mod rollback_batch;
mod gc;

pub(super) use self::providers::handle_update_providers_command;
pub(super) use self::auth::handle_update_auth_command;
pub(super) use self::check::handle_update_status_command;
pub(super) use self::check::handle_update_check_command;
pub(super) use self::detect::handle_update_detect_command;
pub(super) use self::confirm::handle_update_confirm_command;
pub(super) use self::source::handle_update_source_command;
pub(super) use self::plan::handle_update_plan_command;
pub(super) use self::plan::print_update_plan_text;
pub(super) use self::progress::update_progress_printer;
pub(super) use self::apply_all::handle_update_all_command;
pub(super) use self::apply::parse_archives;
pub(super) use self::apply::handle_update_apply_command;
pub(super) use self::rollback_batch::handle_update_rollback_batch_command;
pub(super) use self::gc::handle_update_gc_command;

pub(super) fn handle_update_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("update needs a subcommand; try `update check`"))?;
    return match subcommand.as_str()
    {
        "check" => handle_update_check_command(iter.collect()),
        "status" => handle_update_status_command(iter.collect()),
        "source" => handle_update_source_command(iter.collect()),
        "detect" => handle_update_detect_command(iter.collect()),
        "confirm" => handle_update_confirm_command(iter.collect()),
        "plan" => handle_update_plan_command(iter.collect()),
        "all" => handle_update_all_command(iter.collect()),
        "apply" => handle_update_apply_command(iter.collect()),
        "rollback-batch" => handle_update_rollback_batch_command(iter.collect()),
        "gc" => handle_update_gc_command(iter.collect()),
        "auth" => handle_update_auth_command(iter.collect()),
        "providers" => handle_update_providers_command(iter.collect()),
        other => Err(usage_error(&format!(
            "unknown update subcommand `{other}`; expected check, status, providers, source, plan, all, apply, rollback-batch, gc or auth"
        ))),
    };
}
