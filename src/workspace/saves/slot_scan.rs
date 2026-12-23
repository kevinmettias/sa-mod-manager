//! Listing a save folder's slots using resolved package save rules.

use super::{Serialize, Path, AppError, ErrorContext, fs, collect_files_recursive, OsStr, UNIX_EPOCH};
use crate::game::SaveStrategy;
use crate::prelude::{SaveRules, SaveSpec};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveFile
{
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) mtime_unix: u64,
    pub(crate) slot: Option<u32>,
}

/// Scan `root` using resolved save rules: the loaded package's saves
/// specification. With no rules, no saves are recognised.
pub(crate) fn scan_saves_for_rules(
    root: &Path,
    rules: Option<&SaveRules>,
) -> Result<Vec<SaveFile>, AppError>
{
    return match rules
    {
        Some(SaveRules::Package(spec)) => scan_package_saves(root, spec),
        None => Ok(Vec::new()),
    };
}

fn scan_package_saves(root: &Path, spec: &SaveSpec) -> Result<Vec<SaveFile>, AppError>
{
    let Some(strategy) = spec.strategy.as_ref() else
    {
        return Ok(Vec::new());
    };
    if let SaveStrategy::Custom(strategy_text) = strategy
    {
        let strategy_id = crate::model::StrategyId::parse(strategy_text).map_err(|reason| {
            return AppError::Usage(format!("saves strategy `{strategy_text}`: {reason}"));
        })?;
        let catalogs = crate::capabilities::PackageCatalogs::from_platform();
        let plugin = crate::capabilities::global_strategy_plugin(
            crate::model::StrategyConcern::Saves,
            &strategy_id,
            &catalogs,
        )?
        .ok_or_else(|| {
            return AppError::Usage(format!(
                "saves strategy `{strategy_id}` has no plugin declared for the saves concern"
            ));
        })?;
        return super::plugin::scan_saves_with_plugin(&plugin, root, &strategy_id);
    }
    let paths = match strategy
    {
        SaveStrategy::RuleScan => rule_scan_paths(root, spec)?,
        SaveStrategy::Custom(_) => Vec::new(),
    };
    let mut saves = Vec::new();
    for path in paths
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if !spec.matches_file_name(&name)
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: spec.slot_for_file_name(&name),
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

fn rule_scan_paths(root: &Path, spec: &SaveSpec) -> Result<Vec<std::path::PathBuf>, AppError>
{
    if spec.recursive
    {
        return collect_files_recursive(root);
    }
    return flat_files(root);
}

fn flat_files(root: &Path) -> Result<Vec<std::path::PathBuf>, AppError>
{
    let entries = fs::read_dir(root)
        .with_context(|| format!("read save directory {}", root.display()))?;
    let mut paths = Vec::new();
    for entry in entries
    {
        paths.push(entry?.path());
    }
    return Ok(paths);
}

pub(super) fn modified_unix(metadata: &fs::Metadata) -> u64
{
    return metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}
