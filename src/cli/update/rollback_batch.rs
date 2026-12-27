//! `update rollback-batch`: undo one applied update batch.

use super::{log_warn, AppError, default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PathBuf, require_authorized_rollback, begin_operation_execution, rollback_update_batch, Redeployment, finish_operation_execution, ExecutionRecord, record_operation_verification, VerificationRecord, list_update_batches, print_json_report};

pub(in crate::cli) fn handle_update_rollback_batch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut batch_id: Option<String> = None;
    let mut operation_id: Option<String> = None;
    let mut yes = false;
    let mut redeploy = true;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--yes" => yes = true,
            "--operation" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--operation requires an operation id"));
                };
                operation_id = Some(value);
            }
            "--no-redeploy" => redeploy = false,
            "--json" => json = true,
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
                if batch_id.is_some()
                {
                    return Err(usage_error("update rollback-batch takes one batch id"));
                }
                batch_id = Some(other.to_string());
            }
        }
    }
    let batch_id = batch_id.ok_or_else(|| usage_error("update rollback-batch needs a batch id"))?;
    if !yes
    {
        return Err(usage_error(
            "update rollback-batch restores imported mods; re-run with --yes",
        ));
    }
    crate::reporting::set_quiet(json);
    if let Some(operation_id) = &operation_id
    {
        require_authorized_rollback(&game_root, operation_id, &batch_id)?;
        begin_operation_execution(&game_root, operation_id)?;
    }
    let result = rollback_update_batch(
        &game_root,
        &batch_id,
        if redeploy
        {
            Redeployment::Redeploy
        }
        else
        {
            Redeployment::Skip
        },
    );
    let report = match result
    {
        Ok(report) => report,
        Err(err) =>
        {
            if let Some(operation_id) = &operation_id
            {
                let _ = finish_operation_execution(
        &game_root,
        operation_id,
        ExecutionRecord {
            failed: true,
            summary: format!("rollback failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
                let _ = record_operation_verification(
        &game_root,
        operation_id,
        VerificationRecord {
            verified: false,
            summary: "rollback did not complete, so no postcondition could be verified"
                        .to_string(),
            evidence: vec![format!("{err}")],
        },
        );
            }
            return Err(err);
        }
    };
    if let Some(operation_id) = &operation_id
    {
        let failed = report.batch.status != "rolled-back";
        let evidence = report
            .batch
            .items
            .iter()
            .map(|item| format!("{}: {}", item.mod_id, item.status))
            .collect::<Vec<_>>();
        if let Err(err) = finish_operation_execution(
        &game_root,
        operation_id,
        ExecutionRecord {
            failed,
            summary: format!(
                "batch {} completed with status {}",
                report.batch.batch_id, report.batch.status
            ),
            evidence,
        },
        )
        {
            log_warn!("could not record operation execution: {err}");
        }
        let reread = list_update_batches(&game_root)
            .ok()
            .and_then(|batches| {
                batches
                    .into_iter()
                    .find(|batch| batch.batch_id == report.batch.batch_id)
            });
        let (verified, summary, evidence) = match reread
        {
            Some(batch) =>
            {
                let verified = batch.status == "rolled-back";
                (
                    verified,
                    format!("re-read batch status {}", batch.status),
                    batch
                        .items
                        .iter()
                        .map(|item| format!("{}: {}", item.mod_id, item.status))
                        .collect(),
                )
            }
            None =>
            {
                (
                    false,
                    "batch could not be re-read after rollback".to_string(),
                    Vec::new(),
                )
            }
        };
        if let Err(err) = record_operation_verification(
        &game_root,
        operation_id,
        VerificationRecord {
            verified,
            summary,
            evidence,
        },
        )
        {
            log_warn!("could not record operation verification: {err}");
        }
    }
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("batch: {}  status: {}", report.batch.batch_id, report.batch.status);
    for item in &report.batch.items
    {
        println!("  {}  {}{}", item.mod_id, item.status, item.error
            .as_ref()
            .map(|error| format!("  ({error})"))
            .unwrap_or_default());
    }
    if let Some(root) = &report.environment_rebuilt
    {
        println!("rebuilt environment: {root}");
    }
    return Ok(());
}
