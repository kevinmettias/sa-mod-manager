//! `environment build`: build the copy-on-write game root with the selected isolation flags.

use super::{ForceMode, EnvironmentCommandContext, AppError, usage_error, CowBuildOptions, rebuild_environment_with_options, build_environment_with_options, print_json_report, human_bytes};

/// The isolation flags one environment build selected.
#[derive(Clone, Copy)]
pub(in crate::cli) struct EnvironmentBuildModes
{
    pub(in crate::cli) copy_mode: bool,
    pub(in crate::cli) clone_mode: bool,
    pub(in crate::cli) hardlink_mode: bool,
    pub(in crate::cli) hash_links: bool,
    /// Override the profile's preflight blockers, as `prepare-run --force` does.
    pub(in crate::cli) force: ForceMode,
}

pub(in crate::cli) fn environment_build_command(
    context: EnvironmentCommandContext<'_>,
    modes: EnvironmentBuildModes,
) -> Result<(), AppError>
{
    let selected = [modes.copy_mode, modes.clone_mode, modes.hardlink_mode]
        .into_iter()
        .filter(|mode| *mode)
        .count();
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
        force: modes.force,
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
