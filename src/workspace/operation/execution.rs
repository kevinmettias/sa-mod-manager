//! Starting an authorized operation's execution and recording how it ended.

use super::{Path, AppError, read_operation, OperationState, unix_now, phase_name, OperationPhaseKind, OperationOutcome, write_operation};

pub(crate) fn begin_operation_execution(
    game_root: &Path,
    operation_id: &str,
) -> Result<(), AppError>
{
    let mut operation = read_operation(game_root, operation_id)?;
    if operation.state != OperationState::Authorized
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` is `{:?}`; only an authorized operation can execute",
            operation.state
        )));
    }
    operation.state = OperationState::Executing;
    operation.updated_unix = unix_now();
    let phase_value_2 = phase_name(
        OperationPhaseKind::Execution,
        OperationOutcome::Pending,
        "execution started",
        Vec::new(),
    );
    operation.phases.push(phase_value_2);
    write_operation(game_root, &operation)?;
    return Ok(());
}

/// How an operation's execution ended.
pub(crate) struct ExecutionRecord
{
    pub(crate) failed: bool,
    pub(crate) summary: String,
    pub(crate) evidence: Vec<String>,
}

pub(crate) fn finish_operation_execution(
    game_root: &Path,
    operation_id: &str,
    record: ExecutionRecord,
) -> Result<(), AppError>
{
    let ExecutionRecord {
        failed,
        summary,
        evidence,
    } = record;
    let mut operation = read_operation(game_root, operation_id)?;
    operation.state = if failed
    {
        OperationState::Failed
    }
    else
    {
        OperationState::Executed
    };
    operation.updated_unix = unix_now();
    let execution_phase = phase_name(
        OperationPhaseKind::Execution,
        if failed
        {
            OperationOutcome::Failed
        }
        else
        {
            OperationOutcome::Ok
        },
        summary,
        evidence,
    );
    if let Some(pending) = operation.phases.iter_mut().rev().find(|phase| {
        phase.kind == OperationPhaseKind::Execution
            && phase.outcome == OperationOutcome::Pending
    })
    {
        *pending = execution_phase;
    }
    else
    {
        operation.phases.push(execution_phase);
    }
    write_operation(game_root, &operation)?;
    return Ok(());
}
