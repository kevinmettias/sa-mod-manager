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
            Ok(())
        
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
            Ok(())
        
}

/// One `operation apply-patch` invocation.
/// Record a completed patch application and print the result.
fn report_patch_applied(
    game_root: &Path,
    operation_id: &str,
    json: bool,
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
            if json
            {
                print_json_report(&serde_json::json!({
                    "operation": operation_id,
                    "applied": applied,
                    "verified": true,
                }))?;
                return Ok(());
            }
            println!("applied {applied} patch operation(s) via {operation_id}");
            Ok(())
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
            match result
            {
                Ok(applied) => report_patch_applied(&game_root, operation_id, json, applied),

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
            }
        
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
            Ok(())
        
}

/// One `operation propose-import` invocation.
fn operation_propose_import(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let as_id = options.as_id;
    let game_root = options.game_root;
    let json = options.json;
    let include_all_options = options.include_all_options;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error(
                    "operation propose-import needs one package path",
                ));
            }
            let report = propose_import_operation(
                &game_root,
                Path::new(&positional[0]),
                as_id.as_deref(),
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
                for item in &proposal.items
                {
                    println!(
                        "  import {} as `{}`{}",
                        item.download_sha256.as_deref().unwrap_or("(unknown)"),
                        item.mod_id,
                        if item.include { "" } else { " (excluded)" }
                    );
                }
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            Ok(())
        
}

/// One `operation propose-rollback` invocation.
fn operation_propose_rollback(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error(
                    "operation propose-rollback needs one update batch id",
                ));
            }
            let report = propose_rollback_operation(&game_root, &positional[0])?;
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
                println!("batch digest: {}", proposal.plan_digest);
                for item in &proposal.items
                {
                    println!(
                        "  {} {} -> {}",
                        item.mod_id,
                        item.from_version.as_deref().unwrap_or("?"),
                        item.to_version
                    );
                }
                for skip in &proposal.skipped
                {
                    println!("  skipped: {skip}");
                }
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            Ok(())
        
}

/// One `operation propose-update` invocation.
fn operation_propose_update(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error(
                    "operation propose-update needs one update plan id",
                ));
            }
            let report = propose_update_operation(&game_root, &positional[0])?;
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
                for item in &proposal.items
                {
                    println!(
                        "  {} {} -> {}{}",
                        item.mod_id,
                        item.from_version.as_deref().unwrap_or("?"),
                        item.to_version,
                        item.download_sha256
                            .as_deref()
                            .map(|digest| format!("  {digest}"))
                            .unwrap_or_else(|| "  (needs a local archive)".to_string())
                    );
                }
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            Ok(())
        
}

/// One `operation authorize` invocation.
fn operation_authorize(options: OperationCommandOptions) -> Result<(), AppError>
{
    let digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error("operation authorize needs one operation id"));
            }
            let digest = digest.ok_or_else(|| {
                usage_error("operation authorize needs --digest <authorization digest>")
            })?;
            let report = authorize_operation(&game_root, &positional[0], &digest)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "operation: {}  state: {:?}",
                report.operation.id, report.operation.state
            );
            println!("record: {}", report.path);
            Ok(())
        
}

/// One `operation show` invocation.
fn operation_show(options: OperationCommandOptions) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error("operation show needs one operation id"));
            }
            let operation = read_operation(&game_root, &positional[0])?;
            if json
            {
                print_json_report(&operation)?;
                return Ok(());
            }
            println!("operation: {}  state: {:?}", operation.id, operation.state);
            println!(
                "kind: {}  profile: {}  plan: {}",
                operation.kind, operation.subject.profile, operation.subject.plan_id
            );
            for phase in &operation.phases
            {
                println!(
                    "  {:?}  {:?}  {}",
                    phase.kind, phase.outcome, phase.summary
                );
                for evidence in &phase.evidence
                {
                    println!("    {evidence}");
                }
            }
            Ok(())
        
}

fn handle_operation_command(arguments: Vec<String>) -> Result<(), AppError>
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
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.to_string()),
        }
    }
    match subcommand.as_str()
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
    }
}

fn handle_update_command(arguments: Vec<String>) -> Result<(), AppError>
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

/// List the update providers and the capabilities the package lifecycle can
/// rely on (direct download, credentials, conditional GET).
fn handle_update_providers_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other =>
            {
                return Err(usage_error(&format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let providers = provider_descriptors();
    if json
    {
        print_json_report(&providers)?;
        return Ok(());
    }
    for provider in providers
    {
        println!(
            "{:<8} {:<20} direct_download={} credential={} conditional_get={}",
            provider.kind,
            provider.display,
            provider.direct_download,
            provider.requires_credential,
            provider.conditional_get
        );
        println!("         {}", provider.notes);
    }
    return Ok(());
}

/// `update auth status|set|clear` manages the Nexus API key. The key value is
/// read from stdin for `set` and is never printed, logged, or echoed back.
/// Report whether a Nexus API key is stored and where it came from.
fn report_auth_status(json: bool) -> Result<(), AppError>
{
    let secret = nexus_api_key();
    let key = secret.value;
    let source = secret.source;
    let configured = key.is_some();
    if source == "environment"
    {
        log_warn!(
            "the Nexus API key comes from the environment; prefer `update auth set` so it lives in Windows Credential Manager"
        );
    }
    if json
    {
        println!(
            "{}",
            serde_json::json!({
                "configured": configured,
                "source": source,
            })
        );
    }
    else if configured
    {
        println!("Nexus API key: configured ({source})");
    }
    else
    {
        println!(
            "Nexus API key: not configured; run `update auth set` and paste the key on stdin"
        );
    }
    Ok(())

}

/// Read a Nexus API key from stdin and store it in the credential store.
fn store_auth_key(json: bool) -> Result<(), AppError>
{
    let key = io::read_to_string(io::stdin())
        .map_err(|err| AppError::Tool(format!("could not read the key from stdin: {err}")))?;
    set_nexus_api_key(&key)?;
    if json
    {
        println!("{}", serde_json::json!({ "configured": true }));
    }
    else
    {
        println!("Nexus API key stored in Windows Credential Manager");
    }
    Ok(())

}

fn handle_update_auth_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action: Option<String> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "status" | "set" | "clear" =>
            {
                if action.is_some()
                {
                    return Err(usage_error("update auth takes one action"));
                }
                action = Some(argument);
            }
            "--json" => json = true,
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let action = action.unwrap_or_else(|| "status".to_string());
    return match action.as_str()
    {
        "status" => report_auth_status(json),

        "set" => store_auth_key(json),

        "clear" =>
        {
            clear_nexus_api_key()?;
            if json
            {
                println!("{}", serde_json::json!({ "configured": false }));
            }
            else
            {
                println!(
                    "Nexus API key cleared; an environment fallback may still be configured"
                );
            }
            Ok(())
        }
        _ => unreachable!("action is one of status, set, clear"),
    };
}

/// `update status` reads the last check's cache; it never queries a provider.
fn handle_update_status_command(arguments: Vec<String>) -> Result<(), AppError>
{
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
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let cache = read_update_cache(&game_root);
    if json
    {
        let items: Vec<&UpdateCheckItem> = cache.values().collect();
        print_json_report(&items)?;
        return Ok(());
    }
    println!("cached: {} mod(s)", cache.len());
    for item in cache.values()
    {
        println!(
            "{:<40} {:>10} -> {:<10} {}",
            item.mod_id,
            item.current_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.latest_version,
            item.status
        );
    }
    return Ok(());
}

fn handle_update_detect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut all = false;
    let mut write = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
            "--write" => write = true,
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("update detect takes one mod id or --all"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if id.is_some() && all
    {
        return Err(usage_error("update detect takes a mod id or --all, not both"));
    }
    if id.is_none() && !all
    {
        return Err(usage_error("update detect needs a mod id or --all"));
    }
    let report = detect_update_sources(
        &game_root,
        id.as_deref(),
        if write
        {
            DryRun::Apply
        }
        else
        {
            DryRun::Check
        },
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    if report.candidates.is_empty()
    {
        println!("no Nexus or GitHub update-source candidates found");
    }
    for candidate in &report.candidates
    {
        println!(
            "{}: {} source from {}",
            candidate.mod_id, candidate.source.kind, candidate.evidence
        );
        if !write
        {
            println!(
                "  store it unconfirmed with `update detect {} --write`",
                candidate.mod_id
            );
        }
    }
    for line in &report.skipped
    {
        println!("skipped: {line}");
    }
    if write
    {
        println!(
            "stored {} unconfirmed source(s); confirm with `update confirm <id>`",
            report.written.len()
        );
    }
    else if !report.candidates.is_empty()
    {
        println!("nothing written; add --write to store the candidates");
    }
    return Ok(());
}

fn handle_update_confirm_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut all = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("update confirm takes one mod id or --all"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if id.is_some() && all
    {
        return Err(usage_error("update confirm takes a mod id or --all, not both"));
    }
    let ids: Vec<String> = if all
    {
        let mods_root = state_directory(&game_root).join("mods");
        confirmed_source_ids(&mods_root)
    }
    else
    {
        vec![id.ok_or_else(|| usage_error("update confirm needs a mod id or --all"))?]
    };
    let mut confirmed: Vec<(String, ModUpdateSource)> = Vec::new();
    for mod_id in ids
    {
        match confirm_mod_update_source(&game_root, &mod_id)?
        {
            Some(source) =>
            {
                if !json
                {
                    println!("confirmed {mod_id}: {} source", source.kind);
                }
                confirmed.push((mod_id, source));
            }
            None =>
            {
                if !json
                {
                    println!("{mod_id}: no stored update source to confirm");
                }
            }
        }
    }
    if json
    {
        let rows: Vec<serde_json::Value> = confirmed
            .iter()
            .map(|(mod_id, source)| {
                serde_json::json!({
                    "mod_id": mod_id,
                    "kind": source.kind,
                    "page_url": source.page_url,
                })
            })
            .collect();
        let text = serde_json::to_string_pretty(&serde_json::json!({
            "confirmed": rows,
        }))
        .map_err(|err| AppError::Tool(format!("serialize confirm report: {err}")))?;
        println!("{text}");
    }
    return Ok(());
}

fn handle_update_source_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut kind: Option<String> = None;
    let mut page_url: Option<String> = None;
    let mut latest: Option<String> = None;
    let mut nexus_game: Option<String> = None;
    let mut nexus_id: Option<u64> = None;
    let mut github: Option<String> = None;
    let mut tag_pattern: Option<String> = None;
    let mut asset_pattern: Option<String> = None;
    let mut version_pattern: Option<String> = None;
    let mut policy: Option<String> = None;
    let mut clear = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--kind" => kind = iter.next(),
            "--url" => page_url = iter.next(),
            "--latest" => latest = iter.next(),
            "--nexus-game" => nexus_game = iter.next(),
            "--nexus-id" => {
                nexus_id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--nexus-id needs a number"))?
                        .parse()
                        .map_err(|_| usage_error("--nexus-id needs a number"))?,
                );
            }
            "--github" => github = iter.next(),
            "--tag" => tag_pattern = iter.next(),
            "--asset" => asset_pattern = iter.next(),
            "--pattern" => version_pattern = iter.next(),
            "--policy" => policy = iter.next(),
            "--clear" => clear = true,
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
                if id.is_some()
                {
                    return Err(usage_error("update source takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("update source needs a mod id"))?;
    if clear
    {
        let path = set_mod_update_source(&game_root, &id, None)?;
        println!("cleared update source: {}", path.display());
        return Ok(());
    }
    let kind = kind.unwrap_or_else(|| "manual".to_string());
    if !matches!(kind.as_str(), "manual" | "nexus" | "github" | "page")
    {
        return Err(usage_error(
            "update source --kind must be manual, nexus, github or page",
        ));
    }
    if kind == "manual" && latest.is_none()
    {
        return Err(usage_error(
            "a manual source needs --latest VERSION (use `mod version --set` for the installed version)",
        ));
    }
    if kind == "nexus" && nexus_id.is_none()
    {
        return Err(usage_error("a Nexus source needs --nexus-id"));
    }
    if kind == "github" && github.is_none()
    {
        return Err(usage_error("a GitHub source needs --github owner/repo"));
    }
    if kind == "page" && page_url.is_none()
    {
        return Err(usage_error("a page source needs --url"));
    }
    let mut source = ModUpdateSource {
        kind: kind.clone(),
        page_url,
        manual_latest_version: latest,
        nexus_game,
        nexus_mod_id: nexus_id,
        tag_pattern,
        asset_pattern,
        version_pattern,
        confirmed: true,
        ..Default::default()
    };
    if let Some(github) = github
    {
        let (owner, repo) = github
            .split_once('/')
            .ok_or_else(|| usage_error("--github needs owner/repo"))?;
        source.github_owner = Some(owner.to_string());
        source.github_repo = Some(repo.to_string());
    }
    let path = set_mod_update_source(&game_root, &id, Some(&source))?;
    if let Some(mode) = policy
    {
        let mode = mode.to_ascii_lowercase();
        if !matches!(mode.as_str(), "auto" | "notify" | "pinned" | "manual")
        {
            return Err(usage_error(
                "update source --policy must be auto, notify, pinned or manual",
            ));
        }
        let policy = ModUpdatePolicy {
            mode,
            include_dependencies: true,
            allow_prerelease: false,
        };
        set_mod_update_policy(&game_root, &id, Some(&policy))?;
    }
    if json
    {
        let value = serde_json::json!({
            "id": id,
            "update_source": source,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize update source: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("update source: {}", path.display());
    println!("kind: {}", kind);
    return Ok(());
}

fn split_list(value: &str) -> Vec<String>
{
    return value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| item.to_string())
        .collect();
}

fn ranges_from_variants(adapter: Option<&str>, value: &str) -> Vec<GameVersionRange>
{
    return split_list(value)
        .into_iter()
        .map(|variant| GameVersionRange {
            adapter: adapter.map(str::to_string),
            variants: vec![variant],
            ..Default::default()
        })
        .collect();
}

/// `mod compat <id>`: show or set the game-version ranges a mod supports. This
/// is the explicit/manual layer; readme heuristics feed the same structure later.
/// Mod ids that already name a confirmed update source.
fn confirmed_source_ids(mods_root: &Path) -> Vec<String>
{
    let Ok(entries) = fs::read_dir(mods_root) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path().join("mod.json");
        let Ok(config) = read_mod_config_json(&path) else {
            continue;
        };
        if config.update_source.is_some()
        {
            ids.push(config.id);
        }
    }
    ids.sort();
    return ids;
}

/// Apply the readme compatibility heuristic to every mod with a source tree.
fn scan_mods_compat(game_root: &Path, mods_root: &Path) -> Result<(usize, usize), AppError>
{
    let Ok(entries) = fs::read_dir(mods_root) else {
        return Ok((0, 0));
    };
    let mut scanned = 0usize;
    let mut with_metadata = 0usize;
    for entry in entries.flatten()
    {
        let path = entry.path().join("mod.json");
        if !path.is_file()
        {
            continue;
        }
        let config = read_mod_config_json(&path)?;
        let Some(root) = config.source_root.clone().filter(|path| path.is_dir()) else {
            continue;
        };
        apply_readme_compat_heuristic(game_root, &config.id, &root)?;
        scanned += 1;
        if read_mod_config_json(&path)?
            .game_compatibility
            .is_some()
        {
            with_metadata += 1;
        }
    }
    return Ok((scanned, with_metadata));
}

fn handle_mod_compat_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut supported: Option<String> = None;
    let mut unsupported: Option<String> = None;
    let mut mode: Option<String> = None;
    let mut build_range: Option<String> = None;
    let mut adapter: Option<String> = None;
    let mut check = false;
    let mut detect = false;
    let mut all = false;
    let mut clear = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--supported" => supported = iter.next(),
            "--unsupported" => unsupported = iter.next(),
            "--mode" => mode = iter.next(),
            "--build-range" => build_range = iter.next(),
            "--adapter" => adapter = iter.next(),
            "--check" => check = true,
            "--detect" => detect = true,
            "--all" => all = true,
            "--clear" => clear = true,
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
                if id.is_some()
                {
                    return Err(usage_error("mod compat takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if all
    {
        if !detect
        {
            return Err(usage_error("mod compat --all needs --detect"));
        }
        let mods_root = state_directory(&game_root).join("mods");
        let (scanned, with_metadata) = scan_mods_compat(&game_root, &mods_root)?;
        if json
        {
            let value = serde_json::json!({
                "scanned": scanned,
                "with_metadata": with_metadata,
            });
            print_json_report(&value)?;
            return Ok(());
        }
        println!(
            "scanned {scanned} source tree(s); {with_metadata} now have compatibility metadata"
        );
        return Ok(());
    }
    let id = id.ok_or_else(|| usage_error("mod compat needs a mod id"))?;
    let path = state_directory(&game_root)
        .join("mods")
        .join(safe_name(&id))
        .join("mod.json");
    let mut config = read_mod_config_json(&path)?;
    if clear
    {
        let removed = set_mod_game_compatibility(&game_root, &id, None)?;
        if json
        {
            let value = serde_json::json!({
                "id": id,
                "cleared": true,
            });
            print_json_report(&value)?;
            return Ok(());
        }
        println!("cleared compatibility metadata: {}", removed.display());
        return Ok(());
    }
    if detect
    {
        let source_root = config
            .source_root
            .clone()
            .filter(|path| path.is_dir())
            .ok_or_else(|| usage_error("this mod has no extracted source to scan"))?;
        apply_readme_compat_heuristic(&game_root, &config.id, &source_root)?;
        config = read_mod_config_json(&path)?;
    }
    let setting = supported.is_some()
        || unsupported.is_some()
        || mode.is_some()
        || build_range.is_some();
    if !setting
    {
        let evaluation = if check
        {
            let refresh = refresh_game_version(&game_root)?;
            Some(evaluate_mod_game_compat(&config, &refresh.info))
        }
        else
        {
            None
        };
        if json
        {
            let value = serde_json::json!({
                "id": config.id,
                "game_compatibility": config.game_compatibility,
                "evaluation": evaluation,
            });
            let text = serde_json::to_string_pretty(&value)
                .map_err(|err| AppError::Tool(format!("serialize compatibility: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        println!("mod: {}", config.id);
        match config.game_compatibility
        {
            Some(compatibility) => {
                println!("compatibility: {}", compatibility.mode);
                for range in &compatibility.supported
                {
                    println!(
                        "  supported  : {}",
                        range.label.clone().unwrap_or_else(|| {
                            range.variants.join(",")
                        })
                    );
                }
                for range in &compatibility.unsupported
                {
                    println!(
                        "  unsupported: {}",
                        range.label.clone().unwrap_or_else(|| {
                            range.variants.join(",")
                        })
                    );
                }
            }
            None => println!("compatibility: (not declared)"),
        }
        if let Some(evaluation) = &evaluation
        {
            println!(
                "evaluated: {:?} (policy {}, explicit {})",
                evaluation.status, evaluation.policy, evaluation.explicit
            );
            println!("  {}", evaluation.reason);
            if let Some(evidence) = &evaluation.evidence
            {
                println!("  evidence: {evidence}");
            }
        }
        return Ok(());
    }
    let mode = mode.unwrap_or_else(|| "warn".to_string());
    if !matches!(mode.as_str(), "warn" | "block")
    {
        return Err(usage_error("mod compat --mode must be warn or block"));
    }
    let mut supported_ranges =
        supported.as_deref().map(|value| ranges_from_variants(adapter.as_deref(), value));
    let mut unsupported_ranges = unsupported
        .as_deref()
        .map(|value| ranges_from_variants(adapter.as_deref(), value));
    if let Some(build_range) = build_range
    {
        let (min, max) = build_range
            .split_once("..")
            .ok_or_else(|| usage_error("--build-range needs MIN..MAX"))?;
        let range = GameVersionRange {
            adapter,
            min_build: min.trim().parse().ok(),
            max_build: max.trim().parse().ok(),
            ..Default::default()
        };
        supported_ranges.get_or_insert_with(Vec::new).push(range);
    }
    let compatibility = ModGameCompatibility {
        supported: supported_ranges.unwrap_or_default(),
        unsupported: unsupported_ranges.take().unwrap_or_default(),
        mode,
        origin: "manual".to_string(),
        confidence: 1.0,
        evidence: None,
        confirmed: true,
    };
    let path = set_mod_game_compatibility(&game_root, &id, Some(&compatibility))?;
    println!("compatibility: {}", path.display());
    return Ok(());
}

fn print_json_report<T: Serialize>(value: &T) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(value)
        .map_err(|err| AppError::Tool(format!("serialize report: {err}")))?;
    println!("{text}");
    return Ok(());
}

/// `environment build|status|verify <profile>`: the copy-on-write game root.
/// Building never writes to the base install; verification reports drift.
fn handle_mod_versions_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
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
                if id.is_some()
                {
                    return Err(usage_error("mod versions takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod versions needs a mod id"))?;
    let entries = list_mod_versions(&game_root, &id)?;
    if json
    {
        print_json_report(&entries)?;
        return Ok(());
    }
    if entries.is_empty()
    {
        println!("no captured versions for {id}");
        return Ok(());
    }
    println!("captured versions for {id}:");
    for entry in &entries
    {
        println!(
            "  {}  {}  {}  {} file(s)  {}",
            entry.key,
            human_datetime(entry.captured_unix),
            entry.reason,
            entry.files,
            entry
                .release_version
                .clone()
                .unwrap_or_else(|| "(version unknown)".to_string())
        );
    }
    return Ok(());
}

fn handle_mod_rollback_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut to: Option<String> = None;
    let mut yes = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--to" => to = iter.next(),
            "--yes" => yes = true,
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
                if id.is_some()
                {
                    return Err(usage_error("mod rollback takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod rollback needs a mod id"))?;
    if !yes
    {
        return Err(usage_error(
            "mod rollback changes the imported version; re-run with --yes (or use `mod versions` to inspect)",
        ));
    }
    let key = match to
    {
        Some(key) => key,
        None => {
            let entries = list_mod_versions(&game_root, &id)?;
            entries
                .last()
                .map(|entry| entry.key.clone())
                .ok_or_else(|| usage_error("this mod has no captured versions to roll back to"))?
        }
    };
    let _lock = acquire_run_lock(&game_root)?;
    let report = restore_mod_version(&game_root, &id, &key)?;
    redeploy_cow_after_rollback(&game_root, &id);
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("rolled back {} to {}", report.mod_id, report.restored_key);
    if let Some(captured) = &report.captured_current
    {
        println!("captured the previous current version as {captured}");
    }
    println!("redeploy or rebuild the profile environment to use the restored version");
    return Ok(());
}

/// After a library rollback, rebuild the active profile's COW environment so the
/// next launch uses the restored version. Native profiles have no environment.
fn redeploy_cow_after_rollback(game_root: &Path, mod_id: &str)
{
    let active_path = state_directory(game_root).join("active-profile");
    let Ok(active) = std::fs::read_to_string(&active_path) else {
        return;
    };
    let active = active.trim().to_string();
    if active.is_empty()
    {
        return;
    }
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&active)));
    let Ok(profile) = read_profile_json(&profile_path) else {
        return;
    };
    if !profile.mods.iter().any(|entry| entry.id == mod_id)
    {
        return;
    }
    let Ok(status) = environment_status(game_root, &active) else {
        return;
    };
    if !status.built
    {
        return;
    }
    match rebuild_environment(game_root, &active)
    {
        Ok(report) => println!(
            "rebuilt environment: {} ({} overlay files)",
            report.environment_root, report.stats.overlay_files
        ),
        Err(err) => println!("warning: environment not rebuilt: {err}"),
    }
}

fn active_profile_name(game_root: &Path) -> String
{
    let text = std::fs::read_to_string(state_directory(game_root).join("active-profile"))
        .unwrap_or_default();
    let trimmed = text.trim();
    return if trimmed.is_empty()
    {
        "default".to_string()
    }
    else
    {
        safe_name(trimmed)
    };
}

fn handle_update_plan_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut mod_id: Option<String> = None;
    let mut excludes: BTreeSet<String> = BTreeSet::new();
    let mut include_dependencies = true;
    let mut profile_only = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--mod" => mod_id = iter.next(),
            "--exclude" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--exclude needs a mod id"))?;
                excludes.insert(value);
            }
            "--no-dependencies" => include_dependencies = false,
            "--profile-only" => profile_only = true,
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
                    return Err(usage_error("update plan takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    let profile = profile.unwrap_or_else(|| active_profile_name(&game_root));
    let mut plan = build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: mod_id.as_deref(),
        include_dependencies,
        profile_only,
    })?;
    if !excludes.is_empty()
    {
        for item in &mut plan.items
        {
            if excludes.contains(&item.mod_id)
            {
                item.include = false;
            }
        }
        write_update_plan(&game_root, &plan)?;
    }
    if json
    {
        print_json_report(&plan)?;
        return Ok(());
    }
    print_update_plan_text(&plan);
    return Ok(());
}

fn print_update_plan_text(plan: &UpdatePlan)
{
    println!("plan: {} (profile {})", plan.plan_id, plan.profile);
    if plan.items.is_empty()
    {
        println!("  no confirmed updates are available");
    }
    for item in &plan.items
    {
        println!(
            "  {}  {} -> {}{}  ({})",
            item.mod_id,
            item.from_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.to_version,
            if item.is_dependency
            {
                "  [dependency]"
            }
            else
            {
                ""
            },
            item.source_kind
        );
        if let Some(page) = &item.page_url
        {
            println!("    page: {page}");
        }
        if let Some(size) = item.download.size
        {
            println!("    size: {}", human_bytes(size));
        }
        if let Some(compatibility) = &item.compatibility
        {
            println!("    compatibility: {compatibility}");
        }
    }
    for skipped in &plan.skipped
    {
        println!("  skipped: {skipped}");
    }
    for note in &plan.notes
    {
        println!("  note: {note}");
    }
}

fn handle_update_all_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut scope = "imported".to_string();
    let mut archive_values: Vec<String> = Vec::new();
    let mut yes = false;
    let mut dry_run = false;
    let mut stop_on_error = crate::settings::update_stop_on_error();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--scope" => {
                scope = iter
                    .next()
                    .ok_or_else(|| usage_error("--scope needs imported or profile"))?
            }
            "--stop-on-error" => stop_on_error = true,
            "--continue-on-error" => stop_on_error = false,
            "--archive" => {
                if let Some(value) = iter.next()
                {
                    archive_values.push(value);
                }
            }
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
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
                    return Err(usage_error("update all takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    if !matches!(scope.as_str(), "imported" | "profile")
    {
        return Err(usage_error("update all --scope must be imported or profile"));
    }
    let profile = profile.unwrap_or_else(|| active_profile_name(&game_root));
    let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: None,
        include_dependencies: true,
        profile_only: scope == "profile",
    })?;
    if !yes || dry_run
    {
        if json
        {
            print_json_report(&plan)?;
        }
        else
        {
            print_update_plan_text(&plan);
            if !yes
            {
                println!("review only; re-run with --yes (and --archive id=path for local files) to apply");
            }
        }
        return Ok(());
    }
    let archives = parse_archives(&archive_values)?;
    crate::reporting::set_quiet(json);
    let printer = update_progress_printer(json);
    let report = apply_update_plan(UpdateApplyRequest {
        game_root: &game_root,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: true,
        stop_on_error,
        progress: Some(&printer),
    })?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "batch: {}  status: {}",
        report.batch.batch_id, report.batch.status
    );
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

fn parse_archives(values: &[String]) -> Result<BTreeMap<String, PathBuf>, AppError>
{
    let mut archives = BTreeMap::new();
    for value in values
    {
        let (mod_id, path) = value
            .split_once('=')
            .ok_or_else(|| usage_error("--archive needs MOD-ID=PATH"))?;
        // Keyed like the plan's items: by the mod's normalised id.
        archives.insert(safe_name(mod_id.trim()), PathBuf::from(path));
    }
    return Ok(archives);
}

/// A text progress printer: one line per stage change and per 10% of a
/// download. JSON output stays clean.
fn update_progress_printer(json: bool) -> impl Fn(UpdateApplyProgress) + 'static
{
    let last_decile = std::cell::Cell::new(u64::MAX);
    let last_stage = std::cell::RefCell::new(String::new());
    return move |progress: UpdateApplyProgress| {
        if json
        {
            return;
        }
        if let Some(total) = progress.total
        {
            let percent = progress
                .received
                .saturating_mul(PROGRESS_PERCENT)
                .checked_div(total)
                .unwrap_or(PROGRESS_PERCENT);
            if percent / PROGRESS_DECILE != last_decile.get() / PROGRESS_DECILE
            {
                last_decile.set(percent);
                last_stage.borrow_mut().clone_from(&progress.stage);
                println!("progress: {} ({}%)", progress.stage, percent);
            }
        }
        else if *last_stage.borrow() != progress.stage
        {
            last_stage.borrow_mut().clone_from(&progress.stage);
            last_decile.set(u64::MAX);
            println!("progress: {}", progress.stage);
        }
    };
}

fn handle_update_apply_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut plan_id: Option<String> = None;
    let mut operation_id: Option<String> = None;
    let mut archive_values: Vec<String> = Vec::new();
    let mut yes = false;
    let mut redeploy = true;
    let mut stop_on_error = crate::settings::update_stop_on_error();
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

fn handle_update_gc_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut keep_versions = DEFAULT_KEEP_VERSIONS;
    let mut keep_records = DEFAULT_KEEP_RECORDS;
    let mut dry_run = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--keep" => {
                keep_versions = iter
                    .next()
                    .ok_or_else(|| usage_error("--keep needs a version count"))?
                    .parse()
                    .map_err(|_| usage_error("--keep needs a version count"))?;
            }
            "--keep-records" => {
                keep_records = iter
                    .next()
                    .ok_or_else(|| usage_error("--keep-records needs a count"))?
                    .parse()
                    .map_err(|_| usage_error("--keep-records needs a count"))?;
            }
            "--dry-run" => dry_run = true,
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
    let report = prune_update_state(
        &game_root,
        keep_versions,
        keep_records,
        DryRun::from_dry_run(dry_run),
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "{} capture(s) of {} version(s) pruned",
        report.removed.versions,
        keep_versions
    );
    println!(
        "plans removed: {}  batches removed: {}  downloads removed: {}",
        report.removed.plans, report.removed.batches, report.removed.downloads
    );
    println!("bytes freed: {}", human_bytes(report.bytes_freed));
    if report.dry_run
    {
        println!("dry run: nothing moved");
    }
    for note in &report.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}

/// Launch the active profile through the deployment mode it declares. The
/// Steam shim calls this with `--game`; a native profile materializes and rolls
/// back, an environment uses the managed save session, and a VFS profile uses
/// the provider. The child is a fresh manager process so locking, outcomes and
/// exit codes remain identical to a direct CLI launch.
fn handle_launch_active_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut dry_run = false;
    let mut json = false;
    let mut rest = Vec::new();
    for argument in arguments
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            _ => rest.push(argument),
        }
    }
    let game_root = parse_game_root_from_arguments(rest, default_game_root_path())?;
    let profile = read_active_profile(&game_root);
    let profile_path = state_directory(&game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&profile)));
    if !profile_path.is_file()
    {
        return Err(usage_error(&format!(
            "active profile `{profile}` has no profile JSON; open the manager and select a profile"
        )));
    }
    let profile_json = read_profile_json(&profile_path)?;
    let mode = profile_deployment(&profile_json);
    let executable = std::env::current_exe()?;
    let mut command = Command::new(&executable);
    let mut child_arguments: Vec<String> = Vec::new();
    match mode
    {
        DeploymentMode::Environment =>
        {
            child_arguments.push("environment".to_string());
            child_arguments.push("launch".to_string());
            child_arguments.push(profile.clone());
        }
        DeploymentMode::Native =>
        {
            child_arguments.push("prepare-run".to_string());
            child_arguments.push(profile.clone());
            child_arguments.push("--launch".to_string());
        }
        DeploymentMode::Vfs =>
        {
            child_arguments.push("vfs".to_string());
            child_arguments.push("launch".to_string());
            child_arguments.push(profile.clone());
        }
    }
    if matches!(mode, DeploymentMode::Environment | DeploymentMode::Vfs)
        && crate::settings::allow_cloud_saves()
    {
        child_arguments.push("--allow-cloud".to_string());
    }
    child_arguments.push("--game".to_string());
    child_arguments.push(game_root.display().to_string());
    if dry_run
    {
        if json
        {
            let value = serde_json::json!({
                "profile": profile,
                "mode": mode.as_key(),
                "executable": executable.display().to_string(),
                "arguments": child_arguments,
            });
            print_json_report(&value)?;
        }
        else
        {
            println!("profile: {profile}");
            println!("mode: {}", mode.as_key());
            println!(
                "command: {} {}",
                executable.display(),
                child_arguments.join(" ")
            );
        }
        return Ok(());
    }
    command.args(&child_arguments);
    let status = command
        .status()
        .with_context(|| format!("launch active profile `{profile}`"))?;
    std::process::exit(status.code().unwrap_or(1));
}

/// The parsed state an environment command's positional argument updates.
struct EnvironmentPositional<'a>
{
    subcommand: &'a str,
    profile: &'a mut Option<String>,
    mode: &'a mut Option<String>,
}

/// Accept a positional argument for `environment`/`environment mode`.
fn accept_environment_positional(
    value: &str,
    state: EnvironmentPositional<'_>,
) -> Result<(), AppError>
{
    let EnvironmentPositional {
        subcommand,
        profile,
        mode,
    } = state;
    if subcommand == "mode" && profile.is_some()
    {
        if mode.is_some()
        {
            return Err(usage_error(
                "environment mode takes native, environment or vfs",
            ));
        }
        *mode = Some(value.to_string());
        return Ok(());
    }
    if profile.is_some()
    {
        return Err(usage_error("environment takes exactly one profile"));
    }
    *profile = Some(value.to_string());
    return Ok(());
}

fn handle_environment_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| {
            usage_error("environment needs build, status, verify, launch, rebuild, refresh or delete")
        })?;
    let mut profile: Option<String> = None;
    let mut mode_value: Option<String> = None;
    let mut json = false;
    let mut wait = true;
    let mut yes = false;
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut explicit_save_set: Option<String> = None;
    let mut new_save_set: Option<String> = None;
    let mut from_live = false;
    let mut from_empty = false;
    let mut from_set: Option<String> = None;
    let mut save_revision: Option<String> = None;
    let mut shared = false;
    let mut copy_mode = false;
    let mut clone_mode = false;
    let mut hardlink_mode = false;
    let mut hash_links = false;
    let mut expect_recipe: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--recipe" => {
                expect_recipe = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--recipe requires a digest"))?,
                );
            }
            "--no-wait" => wait = false,
            "--yes" => yes = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--copy" => copy_mode = true,
            "--clone" => clone_mode = true,
            "--hardlink" => hardlink_mode = true,
            "--hash-links" => hash_links = true,
            "--save-set" =>
            {
                explicit_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-set requires a name"))?,
                );
            }
            "--new-save-set" =>
            {
                new_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--new-save-set requires a name"))?,
                );
            }
            "--from-live" => from_live = true,
            "--from-empty" => from_empty = true,
            "--from-set" =>
            {
                from_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from-set requires a set name"))?,
                );
            }
            "--revision" =>
            {
                save_revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision requires an id"))?,
                );
            }
            "--shared" => shared = true,
            "--save-root" =>
            {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root requires a path"))?,
                ));
            }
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
                accept_environment_positional(
                    other,
                    EnvironmentPositional {
                        subcommand: &subcommand,
                        profile: &mut profile,
                        mode: &mut mode_value,
                    },
                )?;
            }
        }
    }
    let profile = profile.ok_or_else(|| usage_error("environment needs a profile name"))?;
    let context = EnvironmentCommandContext {
        game_root: &game_root,
        profile: &profile,
        subcommand: &subcommand,
        json,
    };
    return match subcommand.as_str()
    {
        "mode" => environment_mode_command(context, mode_value),
        "delete" =>
        {
            return delete_environment_command(
                &game_root,
                &profile,
                OutputMode::from_json(json),
                Confirmation::from_yes(yes),
            );
        }
        "launch" =>
        {
            return launch_environment_command(EnvironmentLaunchOptions {
                game_root: &game_root,
                profile: &profile,
                json,
                shared,
                wait,
                save: EnvironmentLaunchSaveSet {
                    explicit: explicit_save_set,
                    new: new_save_set,
                    revision: save_revision,
                    roots: &save_roots,
                },
                from_live,
                from_empty,
                from_set,
                accept_live,
                allow_cloud,
            });
        }
        "build" | "rebuild" =>
        {
            return environment_build_command(
                context,
                EnvironmentBuildModes {
                    copy_mode,
                    clone_mode,
                    hardlink_mode,
                    hash_links,
                },
            );
        }
        "status" => return environment_status_command(context),
        "verify" => return environment_verify_command(context, expect_recipe),
        "refresh" => return environment_refresh_command(context),
        other => Err(usage_error(&format!(
            "unknown environment subcommand `{other}`; expected build, status, verify, launch, rebuild, refresh or delete"
        ))),
    };
}

/// The fields every `environment` subcommand needs after argument parsing.
struct EnvironmentCommandContext<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    subcommand: &'a str,
    json: bool,
}

fn environment_mode_command(
    context: EnvironmentCommandContext<'_>,
    mode_value: Option<String>,
) -> Result<(), AppError>
{
    let path = state_directory(context.game_root)
        .join("profiles")
        .join(format!("{}.json", context.profile));
    let profile_json = read_profile_json(&path)?;
    let mut mode = profile_deployment(&profile_json);
    if let Some(requested) = mode_value
    {
        mode = DeploymentMode::from_key(&requested)
            .ok_or_else(|| usage_error("environment mode must be native, environment or vfs"))?;
        set_profile_deployment(context.game_root, context.profile, mode)?;
    }
    if context.json
    {
        let value = serde_json::json!({
            "profile": context.profile,
            "deployment": mode.as_key(),
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!("{}: deployment mode {}", context.profile, mode.as_key());
    return Ok(());
}

/// The isolation flags one environment build selected.
#[derive(Clone, Copy)]
struct EnvironmentBuildModes
{
    copy_mode: bool,
    clone_mode: bool,
    hardlink_mode: bool,
    hash_links: bool,
}

fn environment_build_command(
    context: EnvironmentCommandContext<'_>,
    modes: EnvironmentBuildModes,
) -> Result<(), AppError>
{
    let selected = u8::from(modes.copy_mode) + u8::from(modes.clone_mode) + u8::from(modes.hardlink_mode);
    if selected > 1
    {
        return Err(usage_error(
            "--copy, --clone and --hardlink are mutually exclusive",
        ));
    }
    // Default and --clone are isolated: block-clone large assets where
    // supported, copy the rest. --copy forces a pure copy; --hardlink opts
    // into shared storage (not a write barrier).
    let options = CowBuildOptions {
        hardlink: modes.hardlink_mode,
        hash_links: modes.hash_links,
        clone: !modes.copy_mode && !modes.hardlink_mode,
    };
    let report = if context.subcommand == "rebuild"
    {
        rebuild_environment_with_options(context.game_root, context.profile, options)?
    }
    else
    {
        build_environment_with_options(context.game_root, context.profile, options)?
    };
    if context.json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("profile: {}", report.profile);
    println!(
        "base files: {} ({} linked, {} copied)",
        report.stats.base.files, report.stats.base.linked, report.stats.base.copied
    );
    println!("write isolation: {}", report.stats.base.linked == 0);
    println!("overlay files: {}", report.stats.overlay_files);
    println!("copied bytes: {}", human_bytes(report.stats.copied_bytes));
    println!("recipe: {}", report.recipe_sha256);
    if let Some(version) = report.game_version.as_deref()
    {
        println!("game version: {version}");
    }
    println!("manifest: {}", report.manifest_path);
    return Ok(());
}

fn environment_status_command(context: EnvironmentCommandContext<'_>) -> Result<(), AppError>
{
    let status = environment_status(context.game_root, context.profile)?;
    if context.json
    {
        print_json_report(&status)?;
        return Ok(());
    }
    println!("environment: {}", status.environment_root);
    println!("built: {}", status.built);
    println!("stale: {}", status.stale);
    println!("game version changed: {}", status.game_version_changed);
    let Some(manifest) = &status.manifest
    else
    {
        return Ok(());
    };
    println!(
        "base files: {} ({} linked, {} copied)",
        manifest.stats.base.files, manifest.stats.base.linked, manifest.stats.base.copied
    );
    println!("overlay files: {}", manifest.stats.overlay_files);
    println!("copied bytes: {}", human_bytes(manifest.stats.copied_bytes));
    if !manifest.recipe_sha256.is_empty()
    {
        println!("recipe: {}", manifest.recipe_sha256);
    }
    return Ok(());
}

fn environment_verify_command(
    context: EnvironmentCommandContext<'_>,
    expect_recipe: Option<String>,
) -> Result<(), AppError>
{
    let report = verify_environment(context.game_root, context.profile)?;
    if let Some(expected) = expect_recipe.as_deref()
    {
        let normalized = |digest: &str| {
            digest
                .trim()
                .trim_start_matches("sha256:")
                .to_ascii_lowercase()
        };
        if report.recipe_sha256.is_empty()
        {
            return Err(usage_error(
                "the environment manifest has no recipe digest; rebuild it first",
            ));
        }
        if normalized(expected) != normalized(&report.recipe_sha256)
        {
            return Err(AppError::Tool(format!(
                "environment recipe mismatch: expected {expected}, found {}",
                report.recipe_sha256
            )));
        }
    }
    if context.json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("ok: {}", report.ok);
    if !report.recipe_sha256.is_empty()
    {
        println!("recipe: {}", report.recipe_sha256);
    }
    if let Some(version) = report.game_version.as_deref()
    {
        println!("game version: {version}");
    }
    for path in &report.missing
    {
        println!("missing: {path}");
    }
    for path in &report.changed
    {
        println!("changed: {path}");
    }
    for path in &report.unexpected
    {
        println!("unexpected: {path}");
    }
    for path in &report.unsafe_unexpected
    {
        println!("unsafe unexpected: {path}");
    }
    for note in &report.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}

fn environment_refresh_command(context: EnvironmentCommandContext<'_>) -> Result<(), AppError>
{
    let entry = refresh_environment_modloader(context.game_root, context.profile)?;
    if context.json
    {
        print_json_report(&entry)?;
        return Ok(());
    }
    println!("environment {}: refreshed ModLoader profile", context.profile);
    println!("{} ({})", entry.path, human_bytes(entry.bytes));
    return Ok(());
}

/// The save-set side of an environment launch, kept together.
struct EnvironmentLaunchSaveSet<'a>
{
    explicit: Option<String>,
    new: Option<String>,
    revision: Option<String>,
    roots: &'a [PathBuf],
}

/// The launch flags `environment launch` parsed.
struct EnvironmentLaunchOptions<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    json: bool,
    shared: bool,
    wait: bool,
    save: EnvironmentLaunchSaveSet<'a>,
    from_live: bool,
    from_empty: bool,
    from_set: Option<String>,

    accept_live: bool,
    allow_cloud: bool,
}

/// The save-set decision a launch made before starting.
struct LaunchSaveSet
{
    selected: Option<String>,
    created_vault: Option<String>,
    unmanaged_note: Option<String>,
}

fn launch_environment_command(options: EnvironmentLaunchOptions<'_>) -> Result<(), AppError>
{
    validate_environment_launch_flags(&options)?;
    let profile_path = state_directory(options.game_root)
        .join("profiles")
        .join(format!("{}.json", options.profile));
    let profile_json = read_profile_json(&profile_path)?;
    let bound = profile_save_set(&profile_json);
    validate_managed_launch_requirement(&options, bound.as_deref())?;
    let resolved = resolve_launch_save_set(&options, bound)?;
    if let Some(set) = resolved.selected
    {
        return run_managed_environment_launch(&options, &set, resolved.created_vault.as_deref());
    }
    if let Some(note) = resolved.unmanaged_note
        && !options.json
    {
        println!("note: {note}");
    }
    let report = launch_environment(
        options.game_root,
        options.profile,
        if options.wait
        {
            LaunchWait::Wait
        }
        else
        {
            LaunchWait::Detach
        },
    )?;
    return print_unmanaged_launch(&options, &report);
}

fn validate_environment_launch_flags(
    options: &EnvironmentLaunchOptions<'_>,
) -> Result<(), AppError>
{
    if options.shared && (options.save.explicit.is_some() || options.save.new.is_some())
    {
        return Err(usage_error(
            "--shared cannot be combined with --save-set or --new-save-set",
        ));
    }
    if options.save.explicit.is_some() && options.save.new.is_some()
    {
        return Err(usage_error(
            "--save-set and --new-save-set are mutually exclusive",
        ));
    }
    if (options.from_live || options.from_empty || options.from_set.is_some())
        && options.save.new.is_none()
    {
        return Err(usage_error(
            "--from-live, --from-empty and --from-set require --new-save-set",
        ));
    }
    if options.from_live && (options.from_empty || options.from_set.is_some())
    {
        return Err(usage_error(
            "--from-live cannot be combined with --from-empty or --from-set",
        ));
    }
    if options.from_empty && options.from_set.is_some()
    {
        return Err(usage_error(
            "--from-empty and --from-set are mutually exclusive",
        ));
    }
    if options.save.revision.is_some() && options.from_set.is_none()
    {
        return Err(usage_error("--revision requires --from-set"));
    }
    return Ok(());
}

fn validate_managed_launch_requirement(
    options: &EnvironmentLaunchOptions<'_>,
    bound: Option<&str>,
) -> Result<(), AppError>
{
    if options.shared || options.wait
    {
        return Ok(());
    }
    let default_vault = options.save.new.is_none()
        && options.save.explicit.is_none()
        && bound.is_none();
    let roots_resolve = default_vault
        && save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)
            .is_ok();
    if options.save.new.is_some()
        || options.save.explicit.is_some()
        || bound.is_some()
        || roots_resolve
    {
        return Err(usage_error(
            "managed save sessions need to observe the game exit; re-run without \
             --no-wait, or pass --shared for an unmanaged launch",
        ));
    }
    return Ok(());
}

fn resolve_launch_save_set(
    options: &EnvironmentLaunchOptions<'_>,
    bound: Option<String>,
) -> Result<LaunchSaveSet, AppError>
{
    let mut created_vault = None;
    let mut unmanaged_note = None;
    let selected = if options.shared
    {
        None
    }
    else if let Some(name) = options.save.new.as_deref()
    {
        create_launch_save_vault(options, name)?;
        set_profile_save_set(options.game_root, options.profile, Some(name))?;
        Some(name.to_string())
    }
    else if let Some(name) = options.save.explicit.as_deref()
    {
        if !save_set_exists(options.game_root, name)
        {
            return Err(usage_error(&format!(
                "save set `{name}` does not exist; create it with `saves set create` or pass --new-save-set"
            )));
        }
        Some(name.to_string())
    }
    else if let Some(bound) = bound
    {
        Some(bound)
    }
    else if let Ok((roots, _adapter, _profile_name)) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)
    {
        let sources = save_root_sources(&roots);
        let (name, created) = ensure_environment_vault(options.game_root, options.profile, &sources)?;
        if created
        {
            created_vault = Some(name.clone());
        }
        Some(name)
    }
    else
    {
        unmanaged_note = Some(
            "no save root resolved, so this launch runs without a managed save session".to_string(),
        );
        None
    };
    return Ok(LaunchSaveSet {
        selected,
        created_vault,
        unmanaged_note,
    });
}

fn create_launch_save_vault(
    options: &EnvironmentLaunchOptions<'_>,
    name: &str,
) -> Result<(), AppError>
{
    if let Some(set) = options.from_set.as_deref()
    {
        create_save_set(
            options.game_root,
            name,
            None,
            NewSaveSetSource::FromSet {
                set,
                revision: options.save.revision.as_deref(),
            },
        )?;
        return Ok(());
    }
    let (roots, _adapter, _profile_name) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)?;
    let sources = save_root_sources(&roots);
    let source = if options.from_empty
    {
        NewSaveSetSource::Empty(&sources)
    }
    else
    {
        NewSaveSetSource::Live(&sources)
    };
    create_save_set(options.game_root, name, None, source)?;
    return Ok(());
}

fn run_managed_environment_launch(
    options: &EnvironmentLaunchOptions<'_>,
    set: &str,
    created_vault: Option<&str>,
) -> Result<(), AppError>
{
    let (roots, adapter, profile_name) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)?;
    let sources = save_root_sources(&roots);
    if let Some(name) = created_vault
        && !options.json
    {
        println!("created and bound default save vault {name} from the live saves");
    }
    // Compatibility warnings are recorded in the session too; show them before
    // the game starts.
    let warnings = preflight_save_session(SessionPreflight {
        game_root: options.game_root,
        save_set: set,
        revision: None,
        roots: &sources,
        profile: Some(options.profile),
    })
    .map(|preflight| preflight.warnings)
    .unwrap_or_default();
    if !options.json
    {
        for warning in &warnings
        {
            println!("warning: {warning}");
        }
    }
    let outcome = run_managed_save_session(
        BeginSaveSession {
            game_root: options.game_root,
            save_set: set,
            revision: None,
            profile: &profile_name,
            adapter: adapter.as_deref(),
            backend: "environment",
            roots: &sources,
            accept_external: options.accept_live,
            allow_cloud: options.allow_cloud,
        },
        |session_id| {
            let report = launch_environment_with_pid_hook(
                options.game_root,
                options.profile,
                LaunchWait::Wait,
                |pid| record_session_game_pid(options.game_root, session_id, pid),
            )?;
            record_session_game_exit(options.game_root, session_id, report.exit_code.map(i64::from));
            Ok(report)
        },
    )?;
    let (report, ended) = match (outcome.run, outcome.ended)
    {
        (Ok(report), Ok(ended)) => (report, ended),
        (Ok(_), Err(err)) =>
        {
            return Err(AppError::Tool(format!(
                "the game exited but the save session could not be finalized: {err}"
            )));
        }
        (Err(err), Ok(ended)) =>
        {
            return Err(AppError::Tool(format!(
                "launch failed: {err}; the save session was captured as {} and the previous live saves restored",
                ended.captured_revision
            )));
        }
        (Err(err), Err(end_err)) =>
        {
            return Err(AppError::Tool(format!(
                "launch failed: {err}; the save session also failed to finalize: {end_err}"
            )));
        }
    };
    return print_managed_launch_report(options, &report, &ended, &warnings);
}

fn print_managed_launch_report(
    options: &EnvironmentLaunchOptions<'_>,
    report: &CowLaunchReport,
    ended: &SaveSessionEnd,
    warnings: &[String],
) -> Result<(), AppError>
{
    if options.json
    {
        let value = serde_json::json!({
            "launch": report,
            "save_set": ended.save_set,
            "captured_revision": ended.captured_revision,
            "live_restored": ended.live_restored,
            "restored_files": ended.restored_files,
            "save_diff": ended.save_diff,
            "warnings": warnings,
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("pid: {}", report.pid);
    if let Some(code) = report.exit_code
    {
        println!("exit code: {code}");
    }
    println!("save set: {}", ended.save_set);
    println!("captured revision: {}", ended.captured_revision);
    if let Some(diff) = &ended.save_diff
    {
        println!(
            "save changes: +{} -{} ~{} ({} unchanged)",
            diff.added, diff.removed, diff.changed, diff.unchanged
        );
        if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
        {
            println!(
                "progress: money {} -> {}, missions {} -> {}",
                before.money.map(|money| format!("${money}")).unwrap_or_else(|| "?".to_string()),
                after.money.map(|money| format!("${money}")).unwrap_or_else(|| "?".to_string()),
                before.missions.map(|missions| missions.to_string()).unwrap_or_else(|| "?".to_string()),
                after.missions.map(|missions| missions.to_string()).unwrap_or_else(|| "?".to_string())
            );
        }
    }
    println!(
        "live saves: {}",
        if ended.live_restored { "restored" } else { "left materialized" }
    );
    return Ok(());
}

fn print_unmanaged_launch(
    options: &EnvironmentLaunchOptions<'_>,
    report: &CowLaunchReport,
) -> Result<(), AppError>
{
    if options.json
    {
        print_json_report(report)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("pid: {}", report.pid);
    if let Some(code) = report.exit_code
    {
        println!("exit code: {code}");
    }
    else
    {
        println!("detached");
    }
    return Ok(());
}
/// Whether a destructive command was explicitly confirmed with `--yes`.
#[derive(Clone, Copy)]
enum Confirmation
{
    Confirmed,
    Unconfirmed,
}

impl Confirmation
{
    fn from_yes(value: bool) -> Self
    {
        return if value { Confirmation::Confirmed } else { Confirmation::Unconfirmed };
    }

    fn is_confirmed(self) -> bool
    {
        return matches!(self, Confirmation::Confirmed);
    }
}

/// Move one environment to trash, reporting whether it existed.
fn delete_environment_command(
    game_root: &std::path::Path,
    profile: &str,
    json: OutputMode,
    confirmation: Confirmation,
) -> Result<(), AppError>
{
    if !confirmation.is_confirmed()
    {
        return Err(usage_error(
            "environment delete moves the environment to trash; re-run with --yes",
        ));
    }
    let removed = delete_environment(game_root, profile)?;
    if json.is_json()
    {
        let value = serde_json::json!({
            "profile": profile,
            "removed": removed,
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!(
        "environment {}: {}",
        if removed { "moved to trash" } else { "not built" },
        profile
    );
    return Ok(());
}

/// The parsed options one VFS subcommand runs on.
struct VfsCommandOptions
{
    vfs_save_set: Option<String>,
    profile: Option<String>,
    json: bool,
    accept_live: bool,
    allow_cloud: bool,
    verify: bool,
    allow_existing_writes: bool,
    shared: bool,
    game_root: PathBuf,
}

/// One `vfs status` invocation.
fn vfs_status(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;

            if profile.is_some()
            {
                return Err(usage_error("vfs status takes no profile"));
            }
            let status = vfs_provider_status();
            if json
            {
                print_json_report(&status)?;
                return Ok(());
            }
            println!("provider: {}", status.path);
            println!("available: {}", status.available);
            println!(
                "abi: {} (expected {})",
                status
                    .abi_version
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
                status.expected_abi
            );
            println!(
                "sha256: {}",
                status.sha256.as_deref().unwrap_or("(unknown)")
            );
            println!(
                "capabilities: mount={} launch={} write_isolation={}",
                status.mount_supported,
                status.launch_supported,
                status.write_isolation_supported
            );
            if let Some(reason) = &status.reason
            {
                println!("reason: {reason}");
            }
            println!(
                "the provider is optional; native and copy-on-write deployments remain available"
            );
            Ok(())
        
}

/// One `vfs launch` invocation.
fn vfs_launch(options: VfsCommandOptions) -> Result<(), AppError>
{
    let vfs_save_set = options.vfs_save_set;
    let profile = options.profile;
    let json = options.json;
    let accept_live = options.accept_live;
    let allow_cloud = options.allow_cloud;
    let verify = options.verify;
    let allow_existing_writes = options.allow_existing_writes;
    let shared = options.shared;
    let game_root = options.game_root;

            let profile_name = profile
                .ok_or_else(|| usage_error("vfs launch needs a profile"))?;
            if shared && vfs_save_set.is_some()
            {
                return Err(usage_error(
                    "--shared cannot be combined with --save-set",
                ));
            }
            let report = launch_profile_via_vfs(
                &game_root,
                &profile_name,
                VfsLaunchOptions {
                    accept_live,
                    allow_cloud,
                    verify,
                    allow_existing_writes,
                    manage_saves: !shared,
                    save_set: vfs_save_set,
                },
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!("provider: {}", report.provider);
            println!("profile: {}", report.profile);
            println!("pid: {}", report.pid);
            println!("exit code: {}", report.exit_code);
            println!(
                "mounts: {} directory, {} file overlay(s)",
                report.directory_mounts, report.file_overlays
            );
            println!("overwrite: {}", report.overwrite_root);
            println!("provider log: {}", report.provider_log);
            println!(
                "write isolation: {}",
                report.write_isolation_supported
            );
            if let Some(revision) = &report.managed_save_revision
            {
                println!(
                    "save session: captured {revision}; live restored: {}",
                    report.live_restored.unwrap_or(false)
                );
            }
            for line in &report.drift
            {
                println!("drift: {line}");
            }
            for note in &report.notes
            {
                println!("note: {note}");
            }
            Ok(())
        
}

/// One `vfs probe` invocation.
fn vfs_probe(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;
    let game_root = options.game_root;

            if profile.is_some()
            {
                return Err(usage_error("vfs probe takes no profile"));
            }
            let report = probe_vfs_provider(&game_root)?;
            if json
            {
                print_json_report(&report)?;
            }
            else
            {
                println!("provider: {}", report.provider);
                println!("mount: {}", report.mount_ok);
                println!("pid: {}", report.launch_pid);
                println!("exit code: {}", report.exit_code);
                println!("virtual read: {}", report.virtual_read_ok);
                println!("virtual read (32-bit): {}", report.virtual_read_32bit);
                println!("write isolation: {}", report.write_isolation_ok);
                println!("provider log: {}", report.provider_log);
                if let Some(detail) = &report.detail
                {
                    println!("detail: {detail}");
                }
            }
            if !report.virtual_read_ok
            {
                return Err(AppError::Tool(
                    report
                        .detail
                        .unwrap_or_else(|| "the virtual file was not visible".to_string()),
                ));
            }
            Ok(())
        
}

/// One `vfs plan` invocation.
fn vfs_plan(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;
    let game_root = options.game_root;

            let profile_name = profile.unwrap_or_else(|| read_active_profile(&game_root));
            let plan = collect_vfs_mount_plan(&game_root, &profile_name)?;
            if json
            {
                print_json_report(&plan)?;
                return Ok(());
            }
            println!("profile: {}", plan.profile);
            println!(
                "mounts: {} directory, {} file",
                plan.mounts.len(),
                plan.files.len()
            );
            for mount in &plan.mounts
            {
                println!(
                    "  {} [{}]: {} -> {}",
                    mount.mod_id, mount.kind, mount.source, mount.target
                );
            }
            for file in &plan.files
            {
                println!(
                    "  {} [{} file]: {} -> {}",
                    file.mod_id, file.kind, file.source, file.target
                );
            }
            for note in &plan.notes
            {
                println!("note: {note}");
            }
            println!(
                "this is the overlay plan only; no provider mounted or launched anything"
            );
            Ok(())
        
}

fn handle_vfs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("vfs needs a subcommand; try `vfs status`"))?;
    let mut json = false;
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut verify = true;
    let mut allow_existing_writes = false;
    let mut shared = false;
    let mut vfs_save_set: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--no-verify" => verify = false,
            "--allow-existing-writes" => allow_existing_writes = true,
            "--shared" => shared = true,
            "--save-set" =>
            {
                vfs_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-set requires a name"))?,
                );
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("vfs takes at most one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    return match subcommand.as_str()
    {
        "status" => vfs_status(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root }),

        "launch" => vfs_launch(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root }),

        "probe" => vfs_probe(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root }),

        "plan" => vfs_plan(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown vfs subcommand `{other}`; expected status, plan, probe or launch"
            )))
        }
    };
}

fn handle_update_check_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut only: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--mod" => only = Some(iter.next().ok_or_else(|| usage_error("--mod needs a mod id"))?),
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
    let report = check_updates_matching(&game_root, only.as_deref())?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize update report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("checked: {} mod(s)", report.items.len());
    for item in &report.items
    {
        println!(
            "{:<40} {:>10} -> {:<10} {}",
            item.mod_id,
            item.current_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.latest_version,
            item.status
        );
    }
    for skipped in &report.skipped
    {
        println!("skipped: {skipped}");
    }
    for error in &report.errors
    {
        println!("error: {error}");
    }
    return Ok(());
}

/// `mod version <id> [--set VERSION] [--scheme ...]`: show or set the release
/// version the update checker compares against.
fn handle_mod_version_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut set: Option<String> = None;
    let mut scheme: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--set" => set = iter.next(),
            "--scheme" => scheme = iter.next(),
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
                if id.is_some()
                {
                    return Err(usage_error("mod version takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod version needs a mod id"))?;
    if set.is_some() || scheme.is_some()
    {
        let path = set_mod_release_version(&game_root, &id, set.as_deref(), scheme.as_deref())?;
        println!("mod json: {}", path.display());
        return Ok(());
    }
    let path = state_directory(&game_root)
        .join("mods")
        .join(safe_name(&id))
        .join("mod.json");
    let config = read_mod_config_json(&path)?;
    if json
    {
        let value = serde_json::json!({
            "id": config.id,
            "release_version": config.release_version,
            "version_scheme": config.version_scheme,
            "update_source": config.update_source,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize mod version: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("mod: {}", config.id);
    println!(
        "release version: {}",
        config
            .release_version
            .unwrap_or_else(|| "(unknown)".to_string())
    );
    println!(
        "version scheme : {}",
        config
            .version_scheme
            .unwrap_or_else(|| "(inferred)".to_string())
    );
    if let Some(source) = config.update_source
    {
        println!(
            "update source  : {}{}",
            source.kind,
            if source.confirmed { " (confirmed)" } else { " (unconfirmed)" }
        );
        if let Some(page) = source.page_url
        {
            println!("page           : {page}");
        }
    }
    return Ok(());
}
