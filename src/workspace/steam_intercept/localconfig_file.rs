//! Reading `localconfig.vdf` and keeping, pruning and restoring its hash-verified backups.

use std::path::Path;
use super::{AppError, ErrorContext, fs, strip_utf8_bom, PathBuf, unix_now, copy_file_atomic, sha256_file, write_text_atomic, SteamInterceptRequest, resolve_steam_paths, is_steam_process_running, SteamInterceptRecord, write_steam_intercept_record};

pub(super) const LOCALCONFIG_BACKUPS: usize = 10;

pub(super) fn read_localconfig(path: &Path) -> Result<String, AppError>
{
    let bytes = fs::read(path)
        .with_context(|| format!("read Steam config {}", path.display()))?;
    let text = String::from_utf8(bytes).map_err(|err| {
        AppError::Usage(format!(
            "Steam config {} is not UTF-8: {err}",
            path.display()
        ))
    })?;
    return Ok(strip_utf8_bom(text));
}

pub(super) fn backup_localconfig(localconfig: &Path, base: &Path) -> Result<PathBuf, AppError>
{
    fs::create_dir_all(base)?;
    let name = format!("{}-localconfig.vdf", unix_now());
    let destination = base.join(name);
    copy_file_atomic(localconfig, &destination)?;
    let hash = sha256_file(&destination)?;
    write_text_atomic(&sidecar_path(&destination), &format!("{hash}\n"))?;
    retain_localconfig_backups(base, LOCALCONFIG_BACKUPS)?;
    return Ok(destination);
}

pub(super) fn retain_localconfig_backups(base: &Path, keep: usize) -> Result<(), AppError>
{
    let backups = localconfig_backups(base);
    let excess = backups.len().saturating_sub(keep);
    if excess == 0
    {
        return Ok(());
    }
    let trash = base.join("trash");
    fs::create_dir_all(&trash)?;
    for backup in backups.iter().take(excess)
    {
        let name = backup
            .file_name()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("backup"));
        let _ = fs::rename(backup, trash.join(&name));
        let _ = fs::rename(sidecar_path(backup), trash.join(format!("{}.sha256", name.display())));
    }
    return Ok(());
}

/// Restore the newest verified `localconfig.vdf` backup. This is a full
/// pre-install restore: it is the fallback when the JSON option record is lost
/// or damaged.
pub(crate) fn restore_steam_intercept_backup(
    request: &SteamInterceptRequest<'_>,
) -> Result<PathBuf, AppError>
{
    let paths = resolve_steam_paths(request)?;
    if request.localconfig.is_none() && is_steam_process_running()
    {
        return Err(AppError::Usage(
            "Steam is running; close it completely before restoring localconfig.vdf".to_string(),
        ));
    }
    let mut backups = localconfig_backups(&paths.backup_dir);
    if backups.is_empty()
        && let Some(legacy) = &paths.legacy
    {
        backups = localconfig_backups(&legacy.backup_dir);
    }
    let Some(latest) = backups.last() else {
        return Err(AppError::Usage(format!(
            "no Steam localconfig backup found under {}",
            paths.backup_dir.display()
        )));
    };
    let sidecar = sidecar_path(latest);
    let expected = fs::read_to_string(&sidecar)
        .map_err(|err| {
            AppError::Usage(format!(
                "backup {} has no readable hash sidecar: {err}",
                latest.display()
            ))
        })?
        .trim()
        .to_string();
    let actual = sha256_file(latest)?;
    if actual != expected
    {
        return Err(AppError::Usage(format!(
            "Steam config backup {} is damaged (expected {expected}, found {actual})",
            latest.display()
        )));
    }
    // A dry run names the verified backup a restore would use, and stops.
    if request.dry_run
    {
        return Ok(latest.clone());
    }
    copy_file_atomic(latest, &paths.localconfig)?;
    let record = SteamInterceptRecord::default();
    write_steam_intercept_record(&paths.record_path, &record)?;
    return Ok(latest.clone());
}

pub(super) fn sidecar_path(backup: &Path) -> PathBuf
{
    return PathBuf::from(format!("{}.sha256", backup.display()));
}

pub(super) fn localconfig_backups(base: &Path) -> Vec<PathBuf>
{
    let Ok(entries) = fs::read_dir(base) else {
        return Vec::new();
    };
    let mut backups: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.ends_with("-localconfig.vdf"))
        })
        .collect();
    backups.sort();
    return backups;
}
