//! `saves runtime status|request|ingest`: the running game's runtime-state bridge.

use super::{AppError, usage_error, default_game_root_path, safe_name, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PathBuf, read_active_profile, OutputMode, Path, runtime_bridge_status, print_json_report, request_runtime_capture, RuntimeCaptureSpec, ingest_runtime_response};

pub(in crate::cli) fn handle_save_runtime_command(arguments: Vec<String>) -> Result<(), AppError>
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
                return Err(AppError::CommandLine(format!(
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

/// Ask the running game's bridge to capture its runtime state.
pub(in crate::cli) struct SaveRuntimeRequestOptions<'a>
{
    pub(in crate::cli) game_root: &'a Path,
    pub(in crate::cli) json: bool,
    pub(in crate::cli) profile: &'a str,
    pub(in crate::cli) reason: &'a str,
    pub(in crate::cli) make_active: bool,
    pub(in crate::cli) positional: &'a [String],
}

/// Report the runtime bridge's handshake state.
pub(in crate::cli) fn save_runtime_status(game_root: &Path, json: OutputMode, profile: &str, positional: &[String]) -> Result<(), AppError>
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

pub(in crate::cli) fn save_runtime_request(options: SaveRuntimeRequestOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let profile = options.profile;
    let reason = options.reason;
    let make_active = options.make_active;
    let positional = options.positional;
    let [save_set] = positional
    else
    {
        return Err(usage_error(
            "saves runtime request needs one save-set name",
        ));
    };
    let report = request_runtime_capture(RuntimeCaptureSpec {
        game_root,
        profile,
        save_set,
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
pub(in crate::cli) fn save_runtime_ingest(game_root: &Path, json: OutputMode, positional: &[String]) -> Result<(), AppError>
{
    let [request_id] = positional
    else
    {
        return Err(usage_error("saves runtime ingest needs one request id"));
    };
    let report = ingest_runtime_response(game_root, request_id)?;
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
