//! `saves replay`: consume a validated `InputTrace` as an ordered replay stream.

use super::{AppError, PathBuf, usage_error, read_replay_trace, write_replay_jsonl, simulate_replay, replay_report, print_json_report};

pub(in crate::cli) fn handle_save_replay_command(arguments: Vec<String>) -> Result<(), AppError>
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
