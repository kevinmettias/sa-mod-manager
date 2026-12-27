//! `saves artifact inspect`: validate an `InputTrace` or emulator state before it is linked as experiment evidence.

use super::{AppError, usage_error, PathBuf, inspect_artifact, print_json_report};

pub(in crate::cli) fn handle_save_artifact_command(arguments: Vec<String>) -> Result<(), AppError>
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
                return Err(AppError::CommandLine(format!(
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
