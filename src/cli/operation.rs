//! `operation`: propose, authorize, apply and inspect typed operations.

use crate::prelude::{AppError, apply_patch_operation, authorize_operation, begin_operation_execution, ErrorContext, ExecutionRecord, finish_operation_execution, list_operations, log_warn, MAX_CONTROL_FILE_BYTES, OptionSelection, Path, PathBuf, propose_deploy_operation, propose_import_operation, propose_patch_operation, propose_rollback_operation, propose_update_operation, read_capped, read_operation, record_operation_verification, require_authorized_patch, VerificationRecord};
use super::{usage_error, print_json_report, OutputMode, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

mod listing;
mod proposals;
mod apply_patch;
mod authorize;

pub(super) use self::listing::operation_list;
pub(super) use self::listing::operation_show;
pub(super) use self::proposals::operation_propose_patch;
pub(super) use self::proposals::operation_propose_deploy;
pub(super) use self::proposals::operation_propose_import;
pub(super) use self::proposals::operation_propose_rollback;
pub(super) use self::proposals::operation_propose_update;
pub(super) use self::apply_patch::operation_apply_patch;
pub(super) use self::authorize::operation_authorize;

/// The parsed options one operation subcommand runs on.
pub(super) struct OperationCommandOptions
{
    pub(super) digest: Option<String>,
    pub(super) as_id: Option<String>,
    pub(super) patch_file: Option<PathBuf>,
    pub(super) game_root: PathBuf,
    pub(super) json: bool,
    pub(super) include_all_options: OptionSelection,
    pub(super) positional: Vec<String>,
}

pub(super) fn handle_operation_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter.next().ok_or_else(|| {
        usage_error(
            "operation needs a subcommand: propose-update, propose-rollback, propose-import, propose-deploy, propose-patch, apply-patch, list, authorize or show",
        )
    })?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut digest: Option<String> = None;
    let mut as_id: Option<String> = None;
    let mut patch_file: Option<PathBuf> = None;
    let mut include_all_options = OptionSelection::DeclaredOnly;
    let mut positional = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--all-options" => include_all_options = OptionSelection::IncludeAll,
            "--file" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--file requires a path"));
                };
                patch_file = Some(PathBuf::from(value));
            }
            "--as-id" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--as-id requires a mod id"));
                };
                as_id = Some(value);
            }
            "--digest" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--digest requires a value"));
                };
                digest = Some(value);
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.to_string()),
        }
    }
    return match subcommand.as_str()
    {
        "list" => operation_list(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-patch" => operation_propose_patch(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "apply-patch" => operation_apply_patch(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-deploy" => operation_propose_deploy(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-import" => operation_propose_import(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-rollback" => operation_propose_rollback(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-update" => operation_propose_update(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "authorize" => operation_authorize(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "show" => operation_show(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown operation subcommand `{other}`; expected propose-update, propose-rollback, propose-import, propose-deploy, propose-patch, apply-patch, list, authorize or show"
            )))
        }
    };
}
