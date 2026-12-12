/// CLI defaults and progress arithmetic.
const SAVE_SET_ARGUMENTS: usize = 2;
const PROGRESS_PERCENT: u64 = 100;
const PROGRESS_DECILE: u64 = 10;
const DEFAULT_KEEP_VERSIONS: usize = 3;
const DEFAULT_KEEP_RECORDS: usize = 20;
/// `update check` / `update status`: the offline update core plus (later)
/// network providers. Both print the same report.
fn handle_game_version_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--refresh" => {}
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let refresh = refresh_game_version(&game_root)?;
    let evaluated = if refresh.changed
    {
        evaluate_all_game_compat(&game_root, &refresh.info)
    }
    else
    {
        Vec::new()
    };
    let incompatible = evaluated
        .iter()
        .filter(|(_, evaluation)| {
            evaluation.status == GameCompatStatus::ExplicitIncompatible
        })
        .count();
    if json
    {
        let mut value = serde_json::to_value(&refresh)
            .map_err(|err| AppError::Tool(format!("serialize game version: {err}")))?;
        if refresh.changed
        {
            value["compatibility_rechecked"] = serde_json::json!(evaluated.len());
            value["explicitly_incompatible"] = serde_json::json!(incompatible);
        }
        print_json_report(&value)?;
        return Ok(());
    }
    println!("game version: {}", refresh.info.display);
    println!("adapter: {}", refresh.info.adapter);
    println!("variant: {}", refresh.info.variant);
    if let Some(numeric) = &refresh.info.numeric_version
    {
        println!("numeric version: {numeric}");
    }
    if let Some(build) = refresh.info.build_id
    {
        println!("steam build: {build}");
    }
    println!("generation: {}", refresh.info.generation);
    if refresh.changed
    {
        println!(
            "game updated from {}",
            refresh
                .previous_display
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string())
        );
        println!(
            "compatibility re-evaluated for {} mod(s){}",
            evaluated.len(),
            if incompatible > 0
            {
                format!("; {incompatible} explicitly incompatible")
            }
            else
            {
                String::new()
            }
        );
    }
    return Ok(());
}

fn handle_overwrites_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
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
                if profile.is_some()
                {
                    return Err(usage_error("overwrites takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    let profile = profile.unwrap_or_else(|| active_profile_name(&game_root));
    let states = collect_overwrite_states(&game_root, &profile)?;
    if json
    {
        print_json_report(&states)?;
        return Ok(());
    }
    println!("overwrites for {profile}:");
    for (id, state) in &states
    {
        if !state.overwrites_others && !state.overwritten
        {
            continue;
        }
        let direction = if state.both
        {
            "both"
        }
        else if state.overwrites_others
        {
            "overrides"
        }
        else
        {
            "overridden"
        };
        let extent = if state.full
        {
            "full"
        }
        else if state.partial
        {
            "partial"
        }
        else
        {
            "clean"
        };
        println!(
            "  {}: wins={} losses={} undecided={} provided={} [{direction}, {extent}]",
            id,
            state.wins,
            state.losses,
            state.undecided,
            state.provided
        );
        for example in &state.win_examples
        {
            println!("    wins: {example}");
        }
        for example in &state.loss_examples
        {
            println!("    loses: {example}");
        }
    }
    return Ok(());
}

/// The parsed options one operation subcommand runs on.
struct OperationCommandOptions
{
    digest: Option<String>,
    as_id: Option<String>,
    patch_file: Option<PathBuf>,
    game_root: PathBuf,
    json: bool,
    include_all_options: OptionSelection,
    positional: Vec<String>,
}

/// One `operation list` invocation.
fn operation_list(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if !positional.is_empty()
            {
                return Err(usage_error("operation list takes no positional argument"));
            }
            let operations = list_operations(&game_root);
            if json
            {
                print_json_report(&serde_json::json!({
                    "operations": operations,
                }))?;
                return Ok(());
            }
            if operations.is_empty()
            {
                println!("no operations recorded");
                return Ok(());
            }
            for operation in &operations
            {
                println!(
                    "{}  {:?}  {}  {} `{}`",
                    operation.id,
                    operation.state,
                    operation.kind,
                    operation.subject.target,
                    operation.subject.plan_id
                );
                if let Some(proposal) = &operation.proposal
                {
                    println!(
                        "  authorization digest: {}",
                        proposal.authorization_digest
                    );
                }
            }
            return Ok(());

}

/// One `operation propose-patch` invocation.
fn operation_propose_patch(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let patch_file = options.patch_file;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != SAVE_SET_ARGUMENTS
            {
                return Err(usage_error(
                    "operation propose-patch needs a profile and a target path",
                ));
            }
            let file = patch_file.as_deref().ok_or_else(|| {
                usage_error("operation propose-patch needs --file <patch.json>")
            })?;
            let text = read_capped(file, MAX_CONTROL_FILE_BYTES)
                .with_context(|| format!("read patch proposal {}", file.display()))?;
            let value: serde_json::Value = serde_json::from_str(&text)
                .map_err(|err| usage_error(&format!("invalid patch proposal: {err}")))?;
            let operations = match value
            {
                serde_json::Value::Array(operations) => operations,
                serde_json::Value::Object(mut object) =>
                {
                    object
                        .remove("operations")
                        .and_then(|value| value.as_array().cloned())
                        .ok_or_else(|| {
                            usage_error(
                                "patch proposal object needs an `operations` array",
                            )
                        })?
                }
                _ =>
                {
                    return Err(usage_error(
                        "patch proposal must be an array of operations or an object with `operations`",
                    ));
                }
            };
            let report = propose_patch_operation(
                &game_root,
                &positional[0],
                &positional[1],
                operations,
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("patch digest: {}", proposal.plan_digest);
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

fn operation_apply_patch(options: OperationCommandOptions) -> Result<(), AppError>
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
fn report_patch_applied(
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

/// One `operation propose-deploy` invocation.
fn operation_propose_deploy(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let include_all_options = options.include_all_options;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error(
                    "operation propose-deploy needs one package path",
                ));
            }
            let report = propose_deploy_operation(
                &game_root,
                Path::new(&positional[0]),
                include_all_options,
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("plan digest: {}", proposal.plan_digest);
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}
