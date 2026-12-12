
fn handle_save_replay_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut check: Option<String> = None;
    let mut json = false;
    let mut simulate = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--simulate" => simulate = true,
            "--output" =>
            {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
                ));
            }
            "--check" =>
            {
                check = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--check needs a digest"))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves replay takes one trace path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves replay needs a trace path"))?;
    let trace = read_replay_trace(&path)?;
    if let Some(expected) = check.as_deref()
    {
        let normalize = |digest: &str| {
            digest
                .trim()
                .trim_start_matches("sha256:")
                .to_ascii_lowercase()
        };
        if normalize(expected) != normalize(&trace.digest)
        {
            return Err(AppError::Tool(format!(
                "replay digest mismatch: expected {expected}, found {}",
                trace.digest
            )));
        }
    }
    if let Some(output) = output.as_deref()
    {
        write_replay_jsonl(&trace, output)?;
    }
    let simulated = if simulate
    {
        Some(simulate_replay(&trace)?)
    }
    else
    {
        None
    };
    let report = replay_report(&trace, output.as_deref(), simulated);
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("trace   : {}", report.path);
        println!("profile : {}", report.profile);
        println!("events  : {}", report.events);
        println!("arrivals: {}", report.arrivals);
        println!("sticks  : {}", report.sticks);
        println!("triggers: {}", report.triggers);
        println!("pointers: {}", report.pointers);
        println!("clicks  : {}", report.clicks);
        println!("duration: {} ms", report.duration_millis);
        println!("digest  : {}", report.digest);
        if let Some(output) = report.output.as_deref()
        {
            println!("stream  : {output}");
        }
        if let Some(state) = report.simulated.as_ref()
        {
            let held = if state.held.is_empty()
            {
                "-".to_string()
            }
            else
            {
                state.held.iter().cloned().collect::<Vec<_>>().join(", ")
            };
            println!("held    : {held}");
            println!(
                "inputs  : {} sticks, {} triggers, {} clicks, {} unresolved arrivals",
                state.sticks.len(),
                state.triggers.len(),
                state.clicks,
                state.unresolved_arrivals
            );
        }
    }
    return Ok(());
}

fn handle_save_artifact_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves artifact needs inspect"))?;
    if subcommand != "inspect"
    {
        return Err(usage_error(&format!(
            "unknown saves artifact subcommand `{subcommand}`; expected inspect"
        )));
    }
    let mut path: Option<PathBuf> = None;
    let mut provider = "input-lab".to_string();
    let mut format: Option<String> = None;
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--provider" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--provider requires a kind"));
                };
                provider = value;
            }
            "--format" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--format requires a name"));
                };
                format = Some(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error(
                        "saves artifact inspect takes one artifact path",
                    ));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| {
        usage_error("saves artifact inspect needs an artifact path")
    })?;
    let inspection = inspect_artifact(&provider, format.as_deref(), &path)?;
    if json
    {
        print_json_report(&inspection)?;
        return Ok(());
    }
    println!("artifact: {}", inspection.path);
    println!(
        "provider: {}; format: {}; kind: {}; valid: {}",
        inspection.provider,
        inspection.format.as_deref().unwrap_or("unspecified"),
        inspection.kind,
        inspection.valid
    );
    if let Some(trace) = &inspection.trace
    {
        println!(
            "trace: profile {}; {} arrival(s), {} stick(s), {} trigger(s), {} pointer(s), {} click(s){}",
            trace.profile,
            trace.arrivals,
            trace.sticks,
            trace.triggers,
            trace.pointers,
            trace.clicks,
            trace
                .duration_millis
                .map(|millis| format!(", {millis} ms span"))
                .unwrap_or_default()
        );
    }
    if let Some(state) = &inspection.emulator
    {
        println!(
            "state: {} byte(s){}{}{}",
            state.bytes,
            state
                .container
                .as_deref()
                .map(|container| format!(", {container} container"))
                .unwrap_or_default(),
            state
                .core
                .as_deref()
                .map(|core| format!(", core {core}"))
                .unwrap_or_default(),
            state
                .entries
                .map(|entries| format!(", {entries} entry/entries"))
                .unwrap_or_default()
        );
        if let Some(marker) = &state.version_marker
        {
            println!("  version marker: {marker}");
        }
        if let Some(version) = &state.state_version
        {
            println!("  state version: {version}");
        }
        if let Some(layout) = &state.layout_sha256
        {
            println!("  layout: {layout}");
        }
        for memory in &state.memory_entries
        {
            println!("  memory: {} ({} bytes)", memory.name, memory.bytes);
        }
        if let Some(context) = &inspection.emulator_context
        {
            println!(
                "  context: core {}{}, system {}, determinism {}",
                context.core_id,
                context
                    .core_version
                    .as_deref()
                    .map(|version| format!(" {version}"))
                    .unwrap_or_default(),
                context.system.as_deref().unwrap_or("unknown"),
                context.determinism.as_deref().unwrap_or("unknown")
            );
            if let Some(image) = &context.image_sha256
            {
                println!("    image: {image}");
            }
            if let Some(config) = &context.config_sha256
            {
                println!("    config: {config}");
            }
        }
    }
    for note in &inspection.notes
    {
        println!("  {note}");
    }
    if !inspection.valid
    {
        return Err(AppError::Usage(format!(
            "artifact {} failed format validation",
            path.display()
        )));
    }
    return Ok(());
}

/// Report the runtime bridge's handshake state.
fn save_runtime_status(game_root: &Path, json: OutputMode, profile: &str, positional: &[String]) -> Result<(), AppError>
{
    if !positional.is_empty()
    {
        return Err(usage_error("saves runtime status takes no positional argument"));
    }
    let status = runtime_bridge_status(game_root, Some(profile));
    if json.is_json()
    {
        print_json_report(&status)?;
        return Ok(());
    }
    println!("bridge: {}", status.path);
    println!(
        "present: {}; valid: {}; alive: {}; stale: {}; active: {}",
        status.present, status.valid, status.alive, status.stale, status.active
    );
    if let Some(adapter) = &status.adapter
    {
        println!(
            "adapter: {adapter}; pid: {}; heartbeat age: {}",
            status.pid.map(|pid| pid.to_string()).unwrap_or_else(|| "?".to_string()),
            status
                .heartbeat_age_secs
                .map(|age| format!("{age}s"))
                .unwrap_or_else(|| "?".to_string())
        );
    }
    if !status.capabilities.is_empty()
    {
        println!("capabilities: {}", status.capabilities.join(", "));
    }
    for note in &status.notes
    {
        println!("  {note}");
    }
    return Ok(());

}

/// Ask the running game's bridge to capture its runtime state.
struct SaveRuntimeRequestOptions<'a>
{
    game_root: &'a Path,
    json: bool,
    profile: &'a str,
    reason: &'a str,
    make_active: bool,
    positional: &'a [String],
}

fn save_runtime_request(options: SaveRuntimeRequestOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let profile = options.profile;
    let reason = options.reason;
    let make_active = options.make_active;
    let positional = options.positional;
    if positional.len() != 1
    {
        return Err(usage_error(
            "saves runtime request needs one save-set name",
        ));
    }
    let report = request_runtime_capture(RuntimeCaptureSpec {
        game_root,
        profile,
        save_set: &positional[0],
        reason,
        make_active,
    })?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("runtime capture request: {}", report.request.id);
    println!("request file: {}", report.path);
    println!("staging directory: {}", report.request.artifact_root);
    println!(
        "the bridge must write its response to the runtime responses directory"
    );
    return Ok(());

}

/// Ingest the bridge's response as a save-set revision.
fn save_runtime_ingest(game_root: &Path, json: OutputMode, positional: &[String]) -> Result<(), AppError>
{
    if positional.len() != 1
    {
        return Err(usage_error("saves runtime ingest needs one request id"));
    }
    let report = ingest_runtime_response(game_root, &positional[0])?;
    if json.is_json()
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "ingested runtime capture {} as revision {}{}",
        report.request_id,
        report.revision,
        if report.made_active { " (active)" } else { "" }
    );
    println!(
        "artifact: {} ({}); format: {}",
        report.artifact_root,
        report.sha256,
        report.format.as_deref().unwrap_or("unspecified")
    );
    return Ok(());

}

fn handle_save_runtime_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter.next().ok_or_else(|| {
        usage_error("saves runtime needs status, request or ingest")
    })?;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut reason = "runtime bridge capture".to_string();
    let mut make_active = false;
    let mut json = false;
    let mut positional = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--active" => make_active = true,
            "--reason" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--reason requires text"));
                };
                reason = value;
            }
            "--profile" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--profile requires a name"));
                };
                profile = Some(safe_name(&value));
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
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    return match subcommand.as_str()
    {
        "status" => save_runtime_status(&game_root, OutputMode::from_json(json), &profile, &positional),

        "request" => save_runtime_request(SaveRuntimeRequestOptions {
            game_root: &game_root,
            json,
            profile: &profile,
            reason: &reason,
            make_active,
            positional: &positional,
        }),

        "ingest" => save_runtime_ingest(&game_root, OutputMode::from_json(json), &positional),

        other =>
        {
            Err(usage_error(&format!(
                "unknown saves runtime subcommand `{other}`; expected status, request or ingest"
            )))
        }
    };
}
