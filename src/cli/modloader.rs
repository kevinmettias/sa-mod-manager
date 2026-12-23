//! `modloader prune`: journaled cleanup of stale manager profile sections in modloader.ini.

use crate::prelude::{acquire_run_lock, AppError, GameFileRewrite, PathBuf, prune_stale_managed_profiles, rewrite_game_file_journaled};
use super::{default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH};

pub(super) fn handle_modloader_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "prune".to_string());
    let mut dry_run = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let loader_label = crate::model::ContentCategory::viewer_label(
        crate::model::ContentViewerKind::LoaderFolders,
        "Loader",
    );
    if subcommand != "prune"
    {
        return Err(usage_error(&format!(
            "unknown subcommand `{subcommand}`; expected prune"
        )));
    }
    let Some(ini) =
        crate::workspace::modloader_layout(&game_root).and_then(|layout| layout.config_file)
    else
    {
        return Err(AppError::Usage(
            format!("{loader_label} runtime is not declared by the loaded game package"),
        ));
    };
    // Held before modloader.ini is read, so a run cannot deploy its own copy
    // between this read and the rewrite; a dry run writes nothing.
    let run_lock = if dry_run
    {
        None
    }
    else
    {
        Some(acquire_run_lock(&game_root)?)
    };
    let prune = prune_stale_managed_profiles(&game_root)?;
    if prune.removed_profiles.is_empty() && !prune.reset_active_profile
    {
        println!("{loader_label} config has no stale managed profiles");
        return Ok(());
    }
    for profile in &prune.removed_profiles
    {
        println!("remove stale section: {profile}");
    }
    if prune.reset_active_profile
    {
        println!("reset [Folder.Config] Profile to Default (managed profile no longer exists)");
    }
    let Some(run_lock) = run_lock
    else
    {
        println!("dry run: {loader_label} config not changed");
        return Ok(());
    };
    let content = prune
        .rendered
        .ok_or_else(|| AppError::Tool("prune produced no content".to_string()))?;
    let journal = rewrite_game_file_journaled(
        &run_lock,
        GameFileRewrite {
            game_root: &game_root,
            path: &ini,
            content: &content,
            // domain-vocabulary: allow: stable journal operation key
            description: "modloader-prune",
        },
    )?;
    println!("rewrote: {}", ini.display());
    println!("journal: {}", journal.display());
    println!("restore with: cleanup-run {}", journal.display());
    return Ok(());
}
