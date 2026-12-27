//! `report state|provenance|gate`: the durable game, library and completion-gate reports.

use crate::prelude::{AppError, collect_completion_gate, collect_provenance_report, collect_state_report, ErrorContext, PathBuf, read_active_profile, render_completion_gate_markdown, render_provenance_markdown, render_state_report_markdown, safe_name, write_text_atomic};
use super::{GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, default_game_root_path};

pub(super) const MAX_POSITIONALS: usize = 2;

pub(super) fn handle_report_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = None;
    let mut output = None;
    let mut positionals: Vec<String> = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => positionals.push(other.to_string()),
        }
    }
    if positionals.len() > MAX_POSITIONALS
    {
        return Err(usage_error("report takes a subcommand and at most one profile"));
    }
    let subcommand = positionals
        .first()
        .cloned()
        .unwrap_or_else(|| "state".to_string());
    let profile = positionals.get(1).cloned();
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let text = match subcommand.as_str()
    {
        "state" =>
        {
            if profile.is_some()
            {
                return Err(usage_error("report state takes no profile"));
            }
            let report = collect_state_report(&game_root)?;
            if json
            {
                serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize state report: {err}")))?
            }
            else
            {
                render_state_report_markdown(&report)
            }
        }
        "provenance" =>
        {
            if profile.is_some()
            {
                return Err(usage_error("report provenance takes no profile"));
            }
            let report = collect_provenance_report(&game_root)?;
            if json
            {
                serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize provenance: {err}")))?
            }
            else
            {
                render_provenance_markdown(&report)
            }
        }
        "gate" =>
        {
            let profile_name = profile
                .map(|name| safe_name(&name))
                .unwrap_or_else(|| read_active_profile(&game_root));
            let report = collect_completion_gate(&game_root, &profile_name)?;
            if json
            {
                serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize completion gate: {err}")))?
            }
            else
            {
                render_completion_gate_markdown(&report)
            }
        }
        other => {
            return Err(AppError::CommandLine(format!(
                "unknown report subcommand `{other}`; expected state, provenance or gate"
            )));
        }
    };
    if let Some(path) = output
    {
        write_text_atomic(&path, &format!("{text}\n"))
            .with_context(|| format!("write report {}", path.display()))?;
        println!("report: {}", path.display());
        return Ok(());
    }
    println!("{text}");
    return Ok(());
}
