
fn find_steam_client_root() -> Option<PathBuf>
{
    for key in ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432", "LOCALAPPDATA"]
    {
        let Some(base) = env::var_os(key) else {
            continue;
        };
        let root = PathBuf::from(base).join("Steam");
        if root.join("userdata").is_dir()
        {
            return Some(root);
        }
    }
    return None;
}

fn read_localconfig(path: &Path) -> Result<String, AppError>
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

fn backup_localconfig(localconfig: &Path, base: &Path) -> Result<PathBuf, AppError>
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

fn retain_localconfig_backups(base: &Path, keep: usize) -> Result<(), AppError>
{
    let backups = localconfig_backups(base);
    if backups.len() <= keep
    {
        return Ok(());
    }
    let trash = base.join("trash");
    fs::create_dir_all(&trash)?;
    for backup in backups.iter().take(backups.len() - keep)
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
    if request.localconfig.is_none() && steam_process_running()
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
    copy_file_atomic(latest, &paths.localconfig)?;
    let record = SteamInterceptRecord::default();
    write_steam_intercept_record(&paths.record_path, &record)?;
    return Ok(latest.clone());
}

fn resolve_steam_paths(request: &SteamInterceptRequest<'_>) -> Result<SteamPaths, AppError>
{
    if let Some(localconfig) = request.localconfig
    {
        let account = request.account.unwrap_or("local").to_string();
        let root = request
            .steam_root
            .map(Path::to_path_buf)
            .or_else(|| localconfig.parent().and_then(Path::parent).map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let parent = localconfig
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        return Ok(SteamPaths {
            steam_root: root,
            account,
            localconfig: localconfig.to_path_buf(),
            record_path: parent.join("steam-launch-options.json"),
            backup_dir: parent.join("steam-backups"),
            legacy: None,
        });
    }
    let steam_root = request
        .steam_root
        .map(Path::to_path_buf)
        .or_else(find_steam_client_root)
        .ok_or_else(|| AppError::Usage("Steam client folder not found".to_string()))?;
    let account = match request.account
    {
        Some(account) => account.to_string(),
        None => active_steam_account(&steam_root).ok_or_else(|| {
            AppError::Usage(format!(
                "no Steam userdata account found under {}",
                steam_root.display()
            ))
        })?,
    };
    let localconfig = steam_root
        .join("userdata")
        .join(&account)
        .join("config")
        .join("localconfig.vdf");
    let base = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("sa-mod-manager");
    fs::create_dir_all(&base)?;
    return Ok(account_steam_paths(steam_root, account, localconfig, &base));
}

fn active_steam_account(steam_root: &Path) -> Option<String>
{
    let userdata = steam_root.join("userdata");
    let loginusers = steam_root.join("config").join("loginusers.vdf");
    if let Ok(text) = fs::read_to_string(&loginusers)
        && let Some(account) = most_recent_account_from_loginusers(&text)
        && userdata.join(&account).is_dir()
    {
        return Some(account);
    }
    let mut newest: Option<(SystemTime, String)> = None;
    let entries = fs::read_dir(&userdata).ok()?;
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.chars().all(|character| character.is_ascii_digit())
        {
            continue;
        }
        let config = entry.path().join("config").join("localconfig.vdf");
        let Ok(metadata) = fs::metadata(&config) else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        if newest
            .as_ref()
            .map(|(time, _)| modified > *time)
            .unwrap_or(true)
        {
            newest = Some((modified, name));
        }
    }
    return newest.map(|(_, name)| name);
}

fn most_recent_account_from_loginusers(text: &str) -> Option<String>
{
    let mut candidate: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(steam_id) = quoted_key(trimmed)
            && steam_id.chars().all(|character| character.is_ascii_digit())
            && steam_id.len() >= STEAM_ID_CHARS
        {
            candidate = Some(steam_id.to_string());
        }
        if trimmed.starts_with("\"MostRecent\"")
            && trimmed.contains("\"1\"")
            && let Some(steam_id) = candidate.as_deref()
        {
            let numeric: u64 = steam_id.parse().ok()?;
            const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;
            if numeric > STEAM_ID64_BASE
            {
                return Some((numeric - STEAM_ID64_BASE).to_string());
            }
        }
    }
    return None;
}

/// Per-account launch-option records are named `<prefix><account>.json`.
pub(crate) const STEAM_RECORD_PREFIX: &str = "steam-launch-options-";

fn quoted_key(line: &str) -> Option<&str>
{
    let rest = line.strip_prefix('"')?;
    let end = rest.find('"')?;
    return Some(&rest[..end]);
}

/// Where one Steam account's launch-option record and localconfig backups
/// live, under the manager's own folder `base`. Each account has its own
/// localconfig.vdf, so the options recorded for it and the copy a restore puts
/// back must be its own: shared, a restore for one account copied another
/// account's newer localconfig over it.
fn account_steam_paths(steam_root: PathBuf, account: String, localconfig: PathBuf, base: &Path) -> SteamPaths
{
    let account_key = safe_name(&account);
    // The record and backups kept before they were per account stay usable
    // for the one account that shared record names.
    let legacy_record = base.join("steam-launch-options.json");
    let legacy = read_steam_intercept_record(&legacy_record)
        .ok()
        .filter(|record| same_localconfig(&record.localconfig, &localconfig))
        .map(|_| LegacySteamState {
            record_path: legacy_record,
            backup_dir: base.join("steam-backups"),
        });
    return SteamPaths {
        steam_root,
        account,
        localconfig,
        // Beside the shared record's old name, so global state snapshots
        // keep covering it (see `state_backup::global_paths`).
        record_path: base.join(format!("{STEAM_RECORD_PREFIX}{account_key}.json")),
        backup_dir: base.join("steam-backups").join(account_key),
        legacy,
    };
}

fn same_localconfig(recorded: &str, localconfig: &Path) -> bool
{
    let normalize = |text: &str| text.replace('\\', "/").to_ascii_lowercase();
    return !recorded.trim().is_empty() && normalize(recorded) == normalize(&localconfig.display().to_string());
}

fn steam_process_running() -> bool
{
    #[cfg(windows)]
    {
        let Ok(output) = Command::new("tasklist")
            .args(["/FO", "CSV", "/NH"])
            .output()
        else {
            return false;
        };
        return String::from_utf8_lossy(&output.stdout)
            .to_ascii_lowercase()
            .contains("\"steam.exe\"");
    }
    #[cfg(not(windows))]
    return {
        return false;
    };
}

fn write_steam_intercept_record(
    path: &Path,
    record: &SteamInterceptRecord,
) -> Result<(), AppError>
{
    before_global_state_write("steam-launch-options", StateWriteKind::Routine)?;
    let text = serde_json::to_string_pretty(record)
        .map_err(|err| AppError::Tool(format!("serialize Steam launch-option record: {err}")))?;
    write_text_atomic(path, &text)?;
    return Ok(());
}

/// The account's launch-option record, or the shared one from before records
/// were kept per account when it names this account.
fn read_account_record(paths: &SteamPaths) -> Result<SteamInterceptRecord, AppError>
{
    if !paths.record_path.exists()
        && let Some(legacy) = &paths.legacy
    {
        return read_steam_intercept_record(&legacy.record_path);
    }
    return read_steam_intercept_record(&paths.record_path);
}

fn tokenize_vdf(text: &str) -> Result<Vec<VdfToken>, AppError>
{
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len()
    {
        match bytes[index]
        {
            b' ' | b'\t' | b'\r' | b'\n' => index += 1,
            b'/' if bytes.get(index + 1) == Some(&b'/') =>
            {
                while index < bytes.len() && bytes[index] != b'\n'
                {
                    index += 1;
                }
            }
            b'{' =>
            {
                tokens.push(VdfToken {
                    kind: VdfTokenKind::Open,
                    start: index,
                    end: index + 1,
                    value: String::new(),
                });
                index += 1;
            }
            b'}' =>
            {
                tokens.push(VdfToken {
                    kind: VdfTokenKind::Close,
                    start: index,
                    end: index + 1,
                    value: String::new(),
                });
                index += 1;
            }
            b'"' =>
            {
                let start = index;
                let value = read_vdf_string(bytes, text, &mut index)?;
                tokens.push(VdfToken {
                    kind: VdfTokenKind::Str,
                    start,
                    end: index,
                    value,
                });
            }
            _ =>
            {
                let start = index;
                while index < bytes.len()
                    && !matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n' | b'{' | b'}')
                {
                    index += 1;
                }
                tokens.push(VdfToken {
                    kind: VdfTokenKind::Bare,
                    start,
                    end: index,
                    value: text[start..index].to_string(),
                });
            }
        }
    }
    return Ok(tokens);
}

/// Read one quoted VDF string, leaving `index` just past its closing quote.
fn read_vdf_string(
    bytes: &[u8],
    text: &str,
    index: &mut usize,
) -> Result<String, AppError>
{
    *index += 1;
    let mut value = String::new();
    while *index < bytes.len()
    {
        match bytes[*index]
        {
            b'"' => break,
            b'\\' => push_escaped_char(text, index, &mut value)?,
            _ =>
            {
                let character = text[*index..]
                    .chars()
                    .next()
                    .ok_or_else(|| {
                        AppError::Usage("invalid UTF-8 in Steam config".to_string())
                    })?;
                value.push(character);
                *index += character.len_utf8();
            }
        }
    }
    if *index >= bytes.len() || bytes[*index] != b'"'
    {
        return Err(AppError::Usage(
            "unterminated string in Steam config".to_string(),
        ));
    }
    *index += 1;
    return Ok(value);
}

/// Decode one backslash escape and append it, advancing past the escaped
/// character. The character is read whole: stepping a single byte past the
/// backslash lands inside one outside ASCII, and the next read of the text
/// then panicked.
fn push_escaped_char(text: &str, index: &mut usize, value: &mut String) -> Result<(), AppError>
{
    *index += 1;
    let escaped = text
        .get(*index..)
        .and_then(|rest| rest.chars().next())
        .ok_or_else(|| AppError::Usage("unterminated escape in Steam config".to_string()))?;
    value.push(match escaped
               {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        other => other,
               });
    *index += escaped.len_utf8();
    return Ok(());
}

/// A quoted VDF string with the value span recorded.
#[derive(Clone, Debug)]
struct VdfToken
{
    kind: VdfTokenKind,
    start: usize,
    end: usize,
    value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VdfTokenKind
{
    Str,
    Open,
    Close,
    Bare,
}

fn read_steam_intercept_record(path: &Path) -> Result<SteamInterceptRecord, AppError>
{
    let Ok(text) = fs::read_to_string(path) else {
        return Ok(SteamInterceptRecord::default());
    };
    return serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!(
            "invalid Steam launch-option record {}: {err}",
            path.display()
        ))
    });
}

fn sidecar_path(backup: &Path) -> PathBuf
{
    return PathBuf::from(format!("{}.sha256", backup.display()));
}

fn localconfig_backups(base: &Path) -> Vec<PathBuf>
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
