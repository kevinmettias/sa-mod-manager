//! `environment status` and `environment verify`: an environment's state and its integrity check.

use super::{EnvironmentCommandContext, AppError, environment_status, print_json_report, human_bytes, verify_environment, usage_error};

pub(in crate::cli) fn environment_status_command(context: EnvironmentCommandContext<'_>) -> Result<(), AppError>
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

pub(in crate::cli) fn environment_verify_command(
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
