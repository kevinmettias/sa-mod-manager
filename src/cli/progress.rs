//! `progress`: evaluate a package's checklist data against a save file.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::progress::{
    ProgressReport, evaluate_progress, load_progress_for_save,
    ManualMarks,
};
use crate::prelude::{
    AppError, Path, PathBuf, SavePolicyOverrides, fs, read_active_profile, resolve_save_policy,
    scan_saves_for_rules,
};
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
    let path = match path
    {
        Some(path) => path,
        None => default_save_path()?,
    };
    let bytes = fs::read(&path)
        .map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
    let codecs = CodecSet::new();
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

pub(super) fn default_save_path() -> Result<PathBuf, AppError>
{
    let game_root = default_game_root_path();
    let profile = read_active_profile(&game_root);
    let policy = resolve_save_policy(&game_root, &profile, &SavePolicyOverrides::default());
    let rules = policy.save_rules();
    let Some(root) = policy.save_root else
    {
        return Err(AppError::Usage(
            "no default save root was resolved; pass a save file".to_string(),
        ));
    };
    let saves = scan_saves_for_rules(&root, rules.as_ref())?;
    let mut newest: Option<(u64, PathBuf)> = None;
    for save in saves
    {
        let candidate = (save.mtime_unix, PathBuf::from(&save.path));
        if newest
            .as_ref()
            .is_none_or(|current| candidate.0 > current.0)
        {
            newest = Some(candidate);
        }
    }
    let Some((_, path)) = newest else
    {
        return Err(AppError::Usage(format!(
            "no save was found under {}; pass a save file",
            root.display()
        )));
    };
    return Ok(path);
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
            println!("  unknown {} ({})", item.id, item.name);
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
