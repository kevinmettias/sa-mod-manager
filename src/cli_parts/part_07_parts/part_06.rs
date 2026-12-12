
fn handle_update_apply_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut plan_id: Option<String> = None;
    let mut operation_id: Option<String> = None;
    let mut archive_values: Vec<String> = Vec::new();
    let mut yes = false;
    let mut redeploy = true;
    let mut stop_on_error = crate::settings::is_update_stop_on_error();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--archive" => {
                if let Some(value) = iter.next()
                {
                    archive_values.push(value);
                }
            }
            "--yes" => yes = true,
            "--operation" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--operation requires an operation id"));
                };
                operation_id = Some(value);
            }
            "--no-redeploy" => redeploy = false,
            "--stop-on-error" => stop_on_error = true,
            "--continue-on-error" => stop_on_error = false,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if plan_id.is_some()
                {
                    return Err(usage_error("update apply takes exactly one plan id"));
                }
                plan_id = Some(other.to_string());
            }
        }
    }
    let plan_id = plan_id.ok_or_else(|| usage_error("update apply needs a plan id"))?;
    if !yes
    {
        return Err(usage_error(
            "update apply changes imported mods; re-run with --yes",
        ));
    }
    let archives = parse_archives(&archive_values)?;
    if let Some(operation_id) = &operation_id
    {
        require_authorized_update(&game_root, operation_id, &plan_id)?;
        begin_operation_execution(&game_root, operation_id)?;
    }
    crate::reporting::set_quiet(json);
    let printer = update_progress_printer(json);
    let result = apply_update_plan(UpdateApplyRequest {
        game_root: &game_root,
        plan_id: &plan_id,
        archives: &archives,
        redeploy,
        stop_on_error,
        progress: Some(&printer),
    });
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
            summary: format!("execution failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
                let _ = record_operation_verification(
        &game_root,
        operation_id,
        VerificationRecord {
            verified: false,
            summary: "execution did not complete, so no postcondition could be verified"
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
        let failed = report.batch.status != "applied";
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
        // Verification re-reads the durable batch instead of trusting the
        // in-memory report that produced it.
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
                let verified = batch.status == "applied";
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
                    "batch could not be re-read after execution".to_string(),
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
        println!(
            "  {}  {} -> {}  {}{}",
            item.mod_id,
            item.from_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.to_version,
            item.status,
            item.error
                .as_ref()
                .map(|error| format!("  ({error})"))
                .unwrap_or_default()
        );
    }
    if let Some(root) = &report.environment_rebuilt
    {
        println!("rebuilt environment: {root}");
    }
    for note in &report.batch.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}

fn handle_update_rollback_batch_command(arguments: Vec<String>) -> Result<(), AppError>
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
                return Err(AppError::Usage(format!(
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
