//! Recording an executed operation's terminal verification outcome.

use super::{Path, AppError, read_operation, OperationState, unix_now, phase_name, OperationPhaseKind, OperationOutcome, write_operation};

/// How an operation's verification ended.
pub(crate) struct VerificationRecord
{
    pub(crate) verified: bool,
    pub(crate) summary: String,
    pub(crate) evidence: Vec<String>,
}

pub(crate) fn record_operation_verification(
    game_root: &Path,
    operation_id: &str,
    record: VerificationRecord,
) -> Result<(), AppError>
{
    let VerificationRecord {
        verified,
        summary,
        evidence,
    } = record;
    let mut operation = read_operation(game_root, operation_id)?;
    if operation.state != OperationState::Executed && operation.state != OperationState::Failed
    {
        return Err(AppError::Usage(format!(
            "operation `{operation_id}` has not executed; verification needs a terminal execution"
        )));
    }
    // A failed execution can only be verified as failed; it can never be
    // promoted to a verified success by the verification record.
    let verified = verified && operation.state == OperationState::Executed;
    operation.state = if verified
    {
        OperationState::Verified
    }
    else
    {
        OperationState::Failed
    };
    operation.updated_unix = unix_now();
    let phase_value = phase_name(
        OperationPhaseKind::Verification,
        if verified
        {
            OperationOutcome::Ok
        }
        else
        {
            OperationOutcome::Failed
        },
        summary,
        evidence,
    );
    operation.phases.push(phase_value);
    write_operation(game_root, &operation)?;
    return Ok(());
}
