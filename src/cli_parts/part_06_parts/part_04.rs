
fn handle_engine_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("engine needs a subcommand; try `engine inspect`"))?;
    if subcommand != "inspect"
    {
        return Err(usage_error(&format!(
            "unknown engine subcommand `{subcommand}`; expected inspect"
        )));
    }
    let mut game_root = default_game_root_path();
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let report = inspect_engine(&game_root)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "engine image: {} ({}, {} bit{})",
        report.image.path,
        report.image.machine,
        if report.image.is_64_bit { BITS_64 } else { BITS_32 },
        if report.image.large_address_aware {
            ", large-address-aware"
        } else {
            ""
        }
    );
    println!(
        "subsystem: {} {}; image base: {}; bytes: {}",
        report.image.subsystem,
        report.image.subsystem_version,
        report.image.image_base,
        report.image.bytes
    );
    if !report.renderer_files.is_empty()
    {
        println!("renderer files: {}", report.renderer_files.join(", "));
    }
    if !report.loader_files.is_empty()
    {
        println!("loader files: {}", report.loader_files.join(", "));
    }
    for note in &report.notes
    {
        println!("  {note}");
    }
    return Ok(());
}

fn handle_runtime_hook_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut adapter: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut pid: Option<u32> = None;
    let mut save_roots = Vec::new();
    let mut once = false;
    let mut heartbeat_secs = DEFAULT_HEARTBEAT_SECS;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--once" => once = true,
            "--game-root" | GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            "--adapter" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--adapter requires a name"));
                };
                adapter = Some(value);
            }
            "--profile" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--profile requires a name"));
                };
                profile = Some(safe_name(&value));
            }
            "--pid" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--pid requires a process id"));
                };
                pid = Some(value.parse::<u32>().map_err(|err| {
                    usage_error(&format!("--pid requires an integer process id: {err}"))
                })?);
            }
            "--heartbeat-secs" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--heartbeat-secs requires a number"));
                };
                heartbeat_secs = value.parse::<u64>().map_err(|err| {
                    usage_error(&format!("--heartbeat-secs requires a positive integer: {err}"))
                })?;
            }
            "--save-root" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-root requires a path"));
                };
                save_roots.push(PathBuf::from(value));
            }
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let adapter = adapter.ok_or_else(|| {
        usage_error("runtime-hook needs --adapter <name>")
    })?;
    let pid = pid.ok_or_else(|| {
        usage_error("runtime-hook needs --pid <game-process-id>")
    })?;
    if save_roots.is_empty()
    {
        return Err(usage_error(
            "runtime-hook needs at least one --save-root <path>",
        ));
    }
    println!(
        "runtime hook registered for {} (pid {pid}){}",
        adapter,
        if once { " (one poll)" } else { "" }
    );
    return run_runtime_hook(RuntimeHookConfig {
        game_root,
        adapter,
        profile,
        pid,
        save_roots,
        once,
        heartbeat_secs,
    });
}

fn handle_storefront_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("storefront needs a subcommand; try `storefront browse <dir>`"))?;
    if subcommand == "install"
    {
        return handle_storefront_install_command(iter.collect());
    }
    if subcommand == "search"
    {
        return handle_storefront_search_command(iter.collect());
    }
    if subcommand == "resolve"
    {
        return handle_storefront_resolve_command(iter.collect());
    }
    if subcommand == "fetch"
    {
        return handle_storefront_fetch_command(iter.collect());
    }
    if subcommand == "acquire"
    {
        return handle_storefront_acquire_command(iter.collect());
    }
    if subcommand == "catalog"
    {
        return handle_storefront_catalog_command(iter.collect());
    }
    if subcommand != "browse"
    {
        return Err(usage_error(&format!(
            "unknown storefront subcommand `{subcommand}`; expected browse"
        )));
    }
    let mut game_root = default_game_root_path();
    let mut source: Option<PathBuf> = None;
    let mut query: Option<String> = None;
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--query" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--query requires text"));
                };
                query = Some(value);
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
            other =>
            {
                if source.is_some()
                {
                    return Err(usage_error(
                        "storefront browse takes one source directory",
                    ));
                }
                source = Some(PathBuf::from(other));
            }
        }
    }
    let source = source.ok_or_else(|| {
        usage_error("storefront browse needs a source directory")
    })?;
    let report = browse_package_source(&game_root, &source, query.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "source: {} — {} package(s), {} installable, {} refused",
        report.source,
        report.entries.len(),
        report.installable,
        report.refused
    );
    for entry in &report.entries
    {
        println!(
            "  {:<12} {:<24} {}{}{}",
            entry.status,
            entry.package_id.as_deref().unwrap_or("-"),
            entry
                .display_name
                .as_deref()
                .map(|name| format!("{name} "))
                .unwrap_or_default(),
            entry.path,
            if entry.already_imported {
                " [imported]"
            } else {
                ""
            }
        );
        if let Some(version) = &entry.version
        {
            println!("    version: {version}");
        }
        for dependency in &entry.dependencies
        {
            println!("    dependency: {dependency}");
        }
        if let Some(error) = &entry.error
        {
            println!("    {error}");
        }
        for warning in &entry.warnings
        {
            println!("    warning: {warning}");
        }
    }
    return Ok(());
}

fn handle_storefront_acquire_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut github: Option<String> = None;
    let mut nexus: Option<(String, u64)> = None;
    let mut asset_name: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut as_id: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--asset" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--asset requires a name"));
                };
                asset_name = Some(value);
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--as-id" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--as-id requires a mod id"));
                };
                as_id = Some(value);
            }
            "--github" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--github requires owner/repo"));
                };
                github = Some(value);
            }
            "--nexus" => nexus = Some(parse_nexus_flag(&mut iter)?),
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let output = output.ok_or_else(|| {
        usage_error("storefront acquire needs --output <file>")
    })?;
    let report = match (github, nexus)
    {
        (Some(repository), None) =>
        {
            let (owner, repo) = repository.split_once('/').ok_or_else(|| {
                usage_error("--github needs owner/repo")
            })?;
            acquire_github_package(GithubAcquire {
                game_root: &game_root,
                owner,
                repo,
                asset_name: asset_name.as_deref(),
                output: &output,
                as_id: as_id.as_deref(),
            })?
        }
        (None, Some((domain, id))) =>
        {
            if asset_name.is_some()
            {
                return Err(usage_error(
                    "Nexus acquire selects the main file; --asset is not used",
                ));
            }
            acquire_nexus_package(NexusAcquire {
                game_root: &game_root,
                domain: &domain,
                mod_id: id,
                output: &output,
                as_id: as_id.as_deref(),
            })?
        }
        _ =>
        {
            return Err(usage_error(
                "storefront acquire needs exactly one of --github owner/repo or --nexus domain mod-id",
            ));
        }
    };
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "downloaded {} ({} bytes, {})",
        report.fetch.asset, report.fetch.bytes, report.fetch.sha256
    );
    println!("import proposal: {}", report.operation);
    println!("record: {}", report.record);
    if let Some(digest) = &report.authorization_digest
    {
        println!("authorization digest: {digest}");
    }
    println!(
        "authorize with `operation authorize {} --digest <digest>`, then `import \"{}\" --operation {}`",
        report.operation, report.fetch.output, report.operation
    );
    return Ok(());
}
