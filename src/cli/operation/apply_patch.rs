//! `operation apply-patch`: apply an authorized patch operation and report it.

use super::{log_warn, OperationCommandOptions, AppError, usage_error, require_authorized_patch, begin_operation_execution, apply_patch_operation, OutputMode, finish_operation_execution, ExecutionRecord, record_operation_verification, VerificationRecord, Path, print_json_report};

pub(in crate::cli) fn operation_apply_patch(options: OperationCommandOptions) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error("operation apply-patch needs one operation id"));
            }
            let operation_id = &positional[0];
            require_authorized_patch(&game_root, operation_id)?;
            begin_operation_execution(&game_root, operation_id)?;
            let result = apply_patch_operation(&game_root, operation_id);
            return match result
            {
                Ok(applied) => report_patch_applied(
                    &game_root,
                    operation_id,
                    OutputMode::from_json(json),
                    applied,
                ),

                Err(err) =>
                {
                    let _ = finish_operation_execution(
        &game_root,
        operation_id,
        ExecutionRecord {
            failed: true,
            summary: format!("patch execution failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
                    let _ = record_operation_verification(
        &game_root,
        operation_id,
        VerificationRecord {
            verified: false,
            summary: "patch execution did not complete".to_string(),
            evidence: Vec::new(),
        },
        );
                    Err(err)
                }
            };

}

/// One `operation apply-patch` invocation.
/// Record a completed patch application and print the result.
pub(in crate::cli) fn report_patch_applied(
    game_root: &Path,
    operation_id: &str,
    json: OutputMode,
    applied: usize,
) -> Result<(), AppError>
{
            if let Err(err) = finish_operation_execution(
game_root,
operation_id,
ExecutionRecord {
    failed: false,
    summary: format!("applied {applied} patch operation(s)"),
    evidence: Vec::new(),
},
)
            {
                log_warn!("could not record patch execution: {err}");
            }
            if let Err(err) = record_operation_verification(
game_root,
operation_id,
VerificationRecord {
    verified: true,
    summary: "the written profile contains the proposed patch operations".to_string(),
    evidence: Vec::new(),
},
)
            {
                log_warn!("could not record patch verification: {err}");
            }
            if json.is_json()
            {
                print_json_report(&serde_json::json!({
                    "operation": operation_id,
                    "applied": applied,
                    "verified": true,
                }))?;
                return Ok(());
            }
            println!("applied {applied} patch operation(s) via {operation_id}");
            return Ok(());
}
