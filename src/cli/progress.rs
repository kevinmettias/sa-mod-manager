//! `progress`: evaluate a package's checklist data against a save file.

use crate::capabilities::package_store::platform_packages;
use crate::capabilities::progress::{
    ManualMarks, ProgressReport, SaveToCheck, load_checklist, unmarkable_items,
};
use crate::prelude::{AppError, Path, PathBuf, fs};
use super::saves::beside::{read_beside_default_save, read_beside_file};
use super::{default_game_root_path, print_json_report, usage_error};

/// What `progress --json` prints.
#[derive(serde::Serialize)]
struct PrintedChecklist<'r>
{
    #[serde(flatten)]
    report: &'r ProgressReport,
    /// The items `saves mark` cannot change in this save.
    cannot_mark: Vec<FixedItem>,
}

#[derive(serde::Serialize)]
struct FixedItem
{
    category: String,
    item: String,
    reason: String,
}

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
    // The rule that finds the save, the codecs that open it and the checklist
    // all come from one look at the packages.
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Usage("the package folders cannot be read".to_string()))?;
    let _run = packages.hold_for_run();
    let install_root = default_game_root_path();
    let (path, bytes, origin) = match path
    {
        Some(path) =>
        {
            let bytes = fs::read(&path)
                .map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            (path, bytes, None)
        }
        None =>
        {
            let save = default_save(&install_root)?;
            (save.path.clone(), save.bytes.clone(), Some(save))
        }
    };
    let codec_root = codec_game_root(&install_root);
    let beside = |name: &str| {
        return match &origin
        {
            Some(save) => read_beside_default_save(save, name),
            None => read_beside_file(&path, name),
        };
    };
    let save = SaveToCheck {
        path: &path,
        bytes: &bytes,
        beside: &beside,
    };
    let Some(checklist) = load_checklist(&save, &codec_root)? else
    {
        return Err(AppError::Usage(format!(
            "no loaded package save layout matches {}",
            path.display()
        )));
    };
    let report = checklist.report(&ManualMarks::default());
    if json
    {
        let cannot_mark = unmarkable_items(&checklist.progress, &checklist.annotated)
            .into_iter()
            .map(|((category, item), reason)| return FixedItem { category, item, reason })
            .collect();
        print_json_report(&PrintedChecklist { report: &report, cannot_mark })?;
        return Ok(());
    }
    print_progress_report(&report, &path);
    return Ok(());
}

pub(super) fn default_save_bytes() -> Result<(PathBuf, Vec<u8>), AppError>
{
    let save = default_save(&default_game_root_path())?;
    return Ok((save.path, save.bytes));
}

fn default_save(game_root: &Path) -> Result<crate::workspace::DefaultSave, AppError>
{
    return crate::workspace::resolve_default_save(game_root)?.ok_or_else(|| {
        AppError::Usage(
            "no default save was found; pass a save file or check the save set and save root"
                .to_string(),
        )
    });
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
    if let Some(game_percent) = report.game_percent_text()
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
        for item in &category.left_out_items
        {
            println!("  left out {} ({}) — this save has no record of it", item.id, item.name);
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
