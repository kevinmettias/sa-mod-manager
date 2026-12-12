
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
            return Ok(());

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
            return Ok(());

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
            return Ok(());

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
            return Ok(());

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
            return Ok(());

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
    return Ok(());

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
    return Ok(());

}
