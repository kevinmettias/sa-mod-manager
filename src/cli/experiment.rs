//! `experiment`: specify, design, bundle, verify and compare experiments.

use crate::prelude::{AppError, compare_experiment_files, ErrorContext, ExperimentDesign, ExperimentResults, export_experiment, export_experiment_bundle, export_experiment_specification, MAX_CONTROL_FILE_BYTES, PathBuf, read_active_profile, read_capped, read_experiment_design, read_experiment_results, safe_name, verify_experiment, write_experiment_design, write_experiment_results};
use super::{default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, print_json_report};

mod results;
mod bundle;
mod design;
mod spec;
mod verify;
mod compare;

pub(super) use self::results::handle_experiment_results_command;
pub(super) use self::bundle::handle_experiment_bundle_command;
pub(super) use self::design::handle_experiment_design_command;
pub(super) use self::spec::handle_experiment_spec_command;
pub(super) use self::verify::handle_experiment_verify_command;
pub(super) use self::compare::handle_experiment_compare_command;

pub(super) fn handle_experiment_command(arguments: Vec<String>) -> Result<(), AppError>
{
    if arguments.first().map(String::as_str) == Some("results")
    {
        return handle_experiment_results_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("bundle")
    {
        return handle_experiment_bundle_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("design")
    {
        return handle_experiment_design_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("spec")
    {
        return handle_experiment_spec_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("verify")
    {
        return handle_experiment_verify_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("compare")
    {
        return handle_experiment_compare_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    let mut game_root = default_game_root_path();
    let mut output: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" =>
            {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
                ));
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
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("experiment takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report = export_experiment(&game_root, &profile, output.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("experiment record: {}", report.path);
    println!("digest: {}", report.record.digest);
    println!(
        "profile: {} environment: {} (built={}, stale={}, write isolated={})",
        report.record.profile,
        report.record.environment.mode,
        report.record.environment.built,
        report.record.environment.stale,
        report.record.environment.write_isolated
    );
    if let Some(set) = &report.record.save_set
    {
        println!(
            "save set: {} active {}{}{}",
            set.name,
            set.active_revision.as_deref().unwrap_or("(none)"),
            set.capture_provider
                .as_deref()
                .map(|provider| format!(" via {provider}"))
                .unwrap_or_default(),
            if set.linked_artifacts.is_empty()
            {
                String::new()
            }
            else
            {
                format!(
                    "; {} linked artifact(s): {}",
                    set.linked_artifacts.len(),
                    set.linked_artifacts
                        .iter()
                        .map(|artifact| artifact.provider.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        );
    }
    println!("mods: {}", report.record.mods.len());
    return Ok(());
}
