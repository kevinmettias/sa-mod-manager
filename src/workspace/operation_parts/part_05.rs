
/// Check that an operation authorizes this exact update batch rollback.
pub(crate) fn require_authorized_rollback(
    game_root: &Path,
    operation_id: &str,
    batch_id: &str,
) -> Result<PackageOperation, AppError>
{
    return require_authorized_target(
        game_root,
        operation_id,
        "update-batch",
        batch_id,
    );
}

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
