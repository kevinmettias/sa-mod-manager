//! `progress`: evaluate a package's checklist data against a save file.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::progress::{
    ProgressReport, evaluate_progress, load_progress_for_save,
    ManualMarks,
};
use crate::prelude::{AppError, Path, PathBuf, fs};
use super::{default_game_root_path, print_json_report, usage_error};

pub(super) fn handle_progress_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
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
                    return Err(usage_error("progress takes at most one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let (path, bytes) = match path
    {
        Some(path) =>
        {
            let bytes = fs::read(&path)
                .map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            (path, bytes)
        }
        None => default_save_bytes()?,
    };
    let catalogs = crate::capabilities::PackageCatalogs::from_platform();
    let codecs = CodecSet::from_catalogs(&catalogs);
    let install_root = default_game_root_path();
    let codec_root = codec_game_root(&install_root);
    let Some((annotated, progress)) = load_progress_for_save(&path, &bytes, &codecs, &codec_root)? else
    {
        return Err(AppError::Usage(format!(
            "no loaded package save layout matches {}",
            path.display()
        )));
    };
    let report = evaluate_progress(&progress, &annotated, &ManualMarks::default());
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    print_progress_report(&report, &path);
    return Ok(());
}

pub(super) fn default_save_bytes() -> Result<(PathBuf, Vec<u8>), AppError>
{
    let game_root = default_game_root_path();
    let save = crate::workspace::resolve_default_save(&game_root)?.ok_or_else(|| {
        AppError::Usage(
            "no default save was found; pass a save file or check the save set and save root"
                .to_string(),
        )
    })?;
    return Ok((save.path, save.bytes));
}

fn print_progress_report(report: &ProgressReport, path: &Path)
{
    println!("save: {}", path.display());
    if let Some(package) = &report.package
    {
        println!(
            "package: {} {} {}",
            package.id, package.version, package.content_identity
        );
    }
    if let Some(game_percent) = &report.game_percent
    {
        println!("game percent: {game_percent}");
    }
    println!(
        "true percent: {:.2}% by item, {:.2}% by category",
        report.true_percent_by_item, report.true_percent_by_category
    );
    for category in &report.categories
    {
        println!(
            "{} ({}) {}/{} {:.2}% missing {} unknown {}",
            category.name,
            category.id,
            category.done,
            category.total,
            category.percent,
            category.missing,
            category.unknown
        );
        for item in &category.missing_items
        {
            println!("  missing {} ({})", item.id, item.name);
        }
        for item in &category.unknown_items
        {
            match &category.unknown_reason
            {
                Some(reason) => println!("  unknown {} ({}) — {reason}", item.id, item.name),
                None => println!("  unknown {} ({})", item.id, item.name),
            }
        }
    }
}

fn codec_game_root(install_root: &Path) -> PathBuf
{
    if crate::settings::default_game_root_source() == "cli-install"
    {
        return install_root.to_path_buf();
    }
    return crate::workspace::active_environment_root(install_root);
}
