//! `profile-export` and `profile-import`: a profile as a portable file.

use super::{AppError, PathBuf, default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, export_profile_bundle, acquire_run_lock, import_profile_bundle, BundleImportRequest, Path};

pub(in crate::cli) fn handle_profile_export_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output requires a path"))?,
                ));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("profile-export takes one profile name"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    let profile = profile.ok_or_else(|| usage_error("profile-export needs a profile name"))?;
    let export = export_profile_bundle(&game_root, &profile, output.as_deref())?;
    println!("profile bundle: {}", export.path);
    println!("mods           : {}", export.mods);
    return Ok(());
}

pub(in crate::cli) fn handle_profile_import_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut bundle: Option<String> = None;
    let mut name: Option<String> = None;
    let mut activate = false;
    let mut force = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--name" => {
                name = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--name requires a profile name"))?,
                );
            }
            "--activate" => activate = true,
            "--force" => force = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if bundle.is_some()
                {
                    return Err(usage_error("profile-import takes one bundle path"));
                }
                bundle = Some(other.to_string());
            }
        }
    }
    let bundle = bundle.ok_or_else(|| usage_error("profile-import needs a bundle path"))?;
    let _run_lock = acquire_run_lock(&game_root)?;
    let result = import_profile_bundle(BundleImportRequest {
        game_root: &game_root,
        bundle_path: Path::new(&bundle),
        name_override: name.as_deref(),
        force,
        activate,
    })?;
    println!("profile: {}", result.profile);
    println!(
        "imported mods: {}, kept existing: {}, in-place sources kept: {}, missing library source: {}",
        result.imported_mods,
        result.kept_existing,
        result.in_place_sources,
        result.missing_library.len()
    );
    for id in &result.missing_library
    {
        println!("  re-import source for: {id}");
    }
    if !result.content_mismatches.is_empty()
    {
        println!(
            "warning: {} mod source(s) differ from the bundle's recorded tree hash; the profile \
             imports, but not the exact environment the bundle describes:",
            result.content_mismatches.len()
        );
        for id in &result.content_mismatches
        {
            println!("  content mismatch: {id}");
        }
    }
    if let Some(launcher) = &result.dropped_launcher
    {
        println!(
            "warning: the bundle names a launcher outside the game folder ({launcher}); it was not \
             imported, so the game's own executable starts. Set a launcher yourself if you need one."
        );
    }
    if !result.dropped_save_folders.is_empty()
    {
        println!(
            "note: the bundle's save folder settings name folders on the exporter's machine ({}); \
             they were not imported, so this install's own save folder is used.",
            result.dropped_save_folders.join(", ")
        );
    }
    if activate
    {
        println!("active profile: {}", result.profile);
    }
    return Ok(());
}
