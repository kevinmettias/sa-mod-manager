//! `gc`: prune old runs within count, size and age limits.

use crate::prelude::{acquire_run_lock, AppError, GcOptions, PathBuf, run_gc_with};
use super::{default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

/// Byte sizes a CLI size accepts, and a percentage scale for confidence.
pub(super) const KIB: u64 = 1024;

pub(super) const MIB: u64 = KIB * 1024;

pub(super) const GIB: u64 = MIB * 1024;

pub(super) const TIB: u64 = GIB * 1024;

pub(super) fn handle_garbage_collection_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut options = GcOptions::default();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--keep" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--keep requires a count"))?;
                options.keep = value
                    .parse::<usize>()
                    .map_err(|err| usage_error(&format!("--keep requires a non-negative integer: {err}")))?;
            }
            "--max-bytes" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--max-bytes requires a size (e.g. 20gb)"))?;
                options.max_bytes = Some(parse_size(&value)?);
            }
            "--max-age-days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--max-age-days requires a number"))?;
                options.max_age_days = Some(
                    value
                        .parse::<u64>()
                        .map_err(|err| usage_error(&format!("--max-age-days requires a number: {err}")))?,
                );
            }
            "--trash-retention-days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--trash-retention-days requires a number"))?;
                options.trash_retention_days = value
                    .parse::<u64>()
                    .map_err(|err| usage_error(&format!("--trash-retention-days requires a number: {err}")))?;
            }
            "--permanent" => options.trash = false,
            "--dry-run" => options.dry_run = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
        }
    }
    let _run_lock = if options.dry_run {
        None
    } else {
        Some(acquire_run_lock(&game_root)?)
    };
    let report = run_gc_with(&game_root, &options)?;
    if json
    {
        let document = serde_json::json!({
            "dry_run": options.dry_run,
            "keep": options.keep,
            "max_bytes": options.max_bytes,
            "max_age_days": options.max_age_days,
            "trash": options.trash,
            "journals": report.journals.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "backups": report.backups.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "staging": report.staging.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "orphan_sources": report.orphan_sources.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "local_packages": report.local_packages.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "backup_store": report.backup_store.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "trash_batches": report.trash_batches.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "freed_bytes": report.freed_bytes,
            "expired_trash_bytes": report.expired_trash_bytes,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize gc: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if report.is_empty()
    {
        println!("nothing to collect");
    }
    else
    {
        println!(
            "{}: {}",
            if options.dry_run { "would free" } else { "freed" },
            report.summary()
        );
        for path in &report.journals
        {
            println!("  journal {}", path.display());
        }
        for path in &report.backups
        {
            println!("  backup  {}", path.display());
        }
        for path in &report.staging
        {
            println!("  staging {}", path.display());
        }
        for path in &report.orphan_sources
        {
            println!("  source  {}", path.display());
        }
        for path in &report.local_packages
        {
            println!("  local   {}", path.display());
        }
        for path in &report.backup_store
        {
            println!("  store   {}", path.display());
        }
        for batch in &report.trash_batches
        {
            println!("  trash   {}", batch.display());
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if options.trash && !options.dry_run && !report.trash_batches.is_empty()
        {
            println!("restore with `trash restore <batch>`; old trash expires after {} day(s)", options.trash_retention_days);
        }
    }
    return Ok(());
}

/// Parse `10`, `512mb`, `20gb`, or `1tb` (case-insensitive) into bytes.
pub(super) fn parse_size(value: &str) -> Result<u64, AppError>
{
    let lower = value.trim().to_ascii_lowercase();
    let (number, multiplier) = if let Some(number) = lower.strip_suffix("tb")
    {
        (number, TIB)
    }
    else if let Some(number) = lower.strip_suffix("gb")
    {
        (number, GIB)
    }
    else if let Some(number) = lower.strip_suffix("mb")
    {
        (number, MIB)
    }
    else if let Some(number) = lower.strip_suffix("kb")
    {
        (number, KIB)
    }
    else
    {
        (lower.as_str(), 1u64)
    };
    let parsed = number
        .trim()
        .parse::<f64>()
        .map_err(|err| usage_error(&format!("--max-bytes requires a size such as 20gb: {err}")))?;
    if !parsed.is_finite() || parsed < 0.0
    {
        return Err(usage_error("--max-bytes requires a non-negative size"));
    }
    return Ok((parsed * multiplier as f64) as u64);
}
