use crate::prelude::*;

/// A Steam id is 17 digits; ten localconfig backups are retained.
const STEAM_ID_CHARS: usize = 17;
const LOCALCONFIG_BACKUPS: usize = 10;
use std::collections::BTreeMap;
use std::path::Path;

/// One supported Steam install that the launch prompt can wrap.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamInterceptApp
{
    pub(crate) app_id: String,
    pub(crate) game_root: String,
    pub(crate) display_name: String,
}

/// One app's launch-option state before and after installation.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamInterceptTarget
{
    pub(crate) app_id: String,
    pub(crate) game_root: String,
    pub(crate) display_name: String,
    pub(crate) current: String,
    pub(crate) proposed: String,
}

/// Result shared by `steam intercept install|status|remove`.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SteamInterceptReport
{
    pub(crate) localconfig: String,
    pub(crate) account: String,
    pub(crate) steam_root: String,
    pub(crate) shim: String,
    pub(crate) manager: String,
    pub(crate) steam_running: bool,
    pub(crate) dry_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) backup: Option<String>,
    pub(crate) changed: usize,
    pub(crate) targets: Vec<SteamInterceptTarget>,
}

/// Inputs for installing or removing the launch-option wrapper.
pub(crate) struct SteamInterceptRequest<'a>
{
    pub(crate) game_roots: &'a [PathBuf],
    pub(crate) shim: &'a Path,
    pub(crate) manager: &'a Path,
    pub(crate) account: Option<&'a str>,
    pub(crate) steam_root: Option<&'a Path>,
    pub(crate) localconfig: Option<&'a Path>,
    pub(crate) replace: bool,
    pub(crate) dry_run: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SteamInterceptRecord
{
    #[serde(default)]
    version: u32,
    #[serde(default)]
    localconfig: String,
    #[serde(default)]
    apps: BTreeMap<String, SteamInterceptRecordApp>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SteamInterceptRecordApp
{
    #[serde(default)]
    previous: String,
    #[serde(default)]
    installed: String,
    /// Whether the app had a `LaunchOptions` key before installation. An
    /// originally absent key must be removed, not left as an empty string.
    #[serde(default)]
    had_value: bool,
}

/// The supported installs the wrapper should cover. With no explicit roots the
/// manager asks Steam's libraries and the game adapters, so a future supported
/// game needs no hardcoded app id here.
pub(crate) fn discover_steam_intercept_apps(game_roots: &[PathBuf]) -> Vec<SteamInterceptApp>
{
    let mut apps: Vec<SteamInterceptApp> = Vec::new();
    if game_roots.is_empty()
    {
        for library in super::steam::collect_steam_library_inventory(&[])
        {
            for install in library.installs
            {
                let root = PathBuf::from(&install.root);
                let Some(app_id) = steam_app_id_for_root(&root) else {
                    continue;
                };
                push_intercept_app(
                    &mut apps,
                    SteamInterceptApp {
                        app_id,
                        game_root: install.root,
                        display_name: install.display_name,
                    },
                );
            }
        }
        return apps;
    }
    for root in game_roots
    {
        let Some(install) = discover_install_at(root) else {
            continue;
        };
        let install_root = PathBuf::from(&install.root);
        let Some(app_id) = steam_app_id_for_root(&install_root) else {
            continue;
        };
        push_intercept_app(
            &mut apps,
            SteamInterceptApp {
                app_id,
                game_root: install.root,
                display_name: install.display_name,
            },
        );
    }
    return apps;
}

fn push_intercept_app(apps: &mut Vec<SteamInterceptApp>, app: SteamInterceptApp)
{
    if apps.iter().any(|known| known.app_id == app.app_id)
    {
        return;
    }
    apps.push(app);
}

fn steam_app_id_for_root(root: &Path) -> Option<String>
{
    return super::steam::collect_steam_status(&[(String::new(), root.to_path_buf())])
        .into_iter()
        .next()
        .and_then(|status| status.app_id);
}

/// Compose the per-app Steam launch option. `%command%` is literal; Steam
/// expands it to its own executable and arguments before starting the shim.
pub(crate) fn compose_steam_launch_option(
    shim: &Path,
    manager: &Path,
    game_root: &Path,
    display_name: &str,
) -> String
{
    return format!(
        "\"{}\" --game \"{}\" --manager \"{}\" --name \"{}\" -- %command%",
        forward_path(shim),
        forward_path(game_root),
        forward_path(manager),
        display_name.replace('"', ""),
    );
}

fn forward_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}

/// Install the wrapper for every discovered supported app.
pub(crate) fn install_steam_intercept(
    request: &SteamInterceptRequest<'_>,
) -> Result<SteamInterceptReport, AppError>
{
    return run_steam_intercept(request, InterceptAction::Install);
}

/// Remove the wrapper, restoring each app's recorded previous value.
pub(crate) fn remove_steam_intercept(
    request: &SteamInterceptRequest<'_>,
) -> Result<SteamInterceptReport, AppError>
{
    return run_steam_intercept(request, InterceptAction::Remove);
}

/// Read the current state without writing anything.
pub(crate) fn status_steam_intercept(
    request: &SteamInterceptRequest<'_>,
) -> Result<SteamInterceptReport, AppError>
{
    let paths = resolve_steam_paths(request)?;
    let text = read_localconfig(&paths.localconfig)?;
    let apps = discover_steam_intercept_apps(request.game_roots);
    if apps.is_empty()
    {
        return Err(AppError::Usage(
            "no supported Steam installs found; pass --game <root> or register an install"
                .to_string(),
        ));
    }
    let targets = apps
        .into_iter()
        .map(|app| {
            let current = current_launch_option(&text, &app.app_id).unwrap_or_default();
            return SteamInterceptTarget {
                app_id: app.app_id,
                game_root: app.game_root,
                display_name: app.display_name,
                proposed: String::new(),
                current,
            };
        })
        .collect();
    return Ok(SteamInterceptReport {
        localconfig: paths.localconfig.display().to_string(),
        account: paths.account,
        steam_root: paths.steam_root.display().to_string(),
        shim: request.shim.display().to_string(),
        manager: request.manager.display().to_string(),
        steam_running: steam_process_running(),
        dry_run: request.dry_run,
        backup: None,
        changed: 0,
        targets,
    });
}

/// Whether the launch prompt is being installed or removed.
#[derive(Clone, Copy)]
enum InterceptAction
{
    Install,
    Remove,
}

impl InterceptAction
{
    fn is_install(self) -> bool
    {
        return matches!(self, InterceptAction::Install);
    }
}

fn run_steam_intercept(
    request: &SteamInterceptRequest<'_>,
    action: InterceptAction,
) -> Result<SteamInterceptReport, AppError>
{
    let install = action.is_install();
    let paths = resolve_steam_paths(request)?;
    let running = steam_process_running();
    if install && running && request.localconfig.is_none()
    {
        return Err(AppError::Usage(
            "Steam is running; close Steam completely before installing the launch prompt (Steam \
             rewrites localconfig.vdf on exit)"
                .to_string(),
        ));
    }
    let apps = discover_steam_intercept_apps(request.game_roots);
    if apps.is_empty()
    {
        return Err(AppError::Usage(
            "no supported Steam installs found; pass --game <root> or register an install"
                .to_string(),
        ));
    }
    if install && !request.shim.is_file()
    {
        return Err(AppError::Usage(format!(
            "Steam launch shim not found: {}; build it with `cargo build --release --bin \
             sa-mod-manager-shim`",
            request.shim.display()
        )));
    }
    let text = read_localconfig(&paths.localconfig)?;
    let record_path = paths.record_path.clone();
    let mut record = read_steam_intercept_record(&record_path)?;
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut targets: Vec<SteamInterceptTarget> = Vec::new();
    for app in apps
    {
        let current = current_launch_option(&text, &app.app_id).unwrap_or_default();
        let had_value = locate_launch_option(&text, &app.app_id)?
            .value
            .is_some();
        let proposed = if install
        {
            compose_steam_launch_option(
                request.shim,
                request.manager,
                Path::new(&app.game_root),
                &app.display_name,
            )
        }
        else
        {
            record
                .apps
                .get(&app.app_id)
                .map(|entry| entry.previous.clone())
                .unwrap_or_default()
        };
        targets.push(SteamInterceptTarget {
            app_id: app.app_id.clone(),
            game_root: app.game_root.clone(),
            display_name: app.display_name.clone(),
            current: current.clone(),
            proposed: proposed.clone(),
        });
        if current == proposed
        {
            continue;
        }
        if install && current.contains("%command%") && !request.replace
        {
            return Err(AppError::Usage(format!(
                "app {} already has a %command% wrapper ({}); remove it or pass --replace",
                app.app_id, current
            )));
        }
        if install && !current.is_empty() && !request.replace
        {
            return Err(AppError::Usage(format!(
                "app {} already has launch options ({}); pass --replace to overwrite them",
                app.app_id, current
            )));
        }
        if !install && current.is_empty()
        {
            continue;
        }
        if !install
            && proposed.is_empty()
            && !record
                .apps
                .get(&app.app_id)
                .map(|entry| entry.had_value)
                .unwrap_or(true)
        {
            if let Some(edit) = launch_option_removal_edit(&text, &app.app_id)?
            {
                edits.push(edit);
            }
            record.apps.remove(&app.app_id);
            continue;
        }
        let edit = launch_option_edit(&text, &app.app_id, &proposed)?;
        edits.push(edit);
        if install
        {
            if let Some(entry) = record.apps.get_mut(&app.app_id)
            {
                entry.installed = proposed;
            }
            else
            {
                record.apps.insert(
                    app.app_id,
                    SteamInterceptRecordApp {
                        previous: current,
                        installed: proposed,
                        had_value,
                    },
                );
            }
        }
        else
        {
            record.apps.remove(&app.app_id);
        }
    }
    let report = SteamInterceptReport {
        localconfig: paths.localconfig.display().to_string(),
        account: paths.account,
        steam_root: paths.steam_root.display().to_string(),
        shim: request.shim.display().to_string(),
        manager: request.manager.display().to_string(),
        steam_running: running,
        dry_run: request.dry_run,
        backup: None,
        changed: edits.len(),
        targets,
    };
    if request.dry_run || edits.is_empty()
    {
        return Ok(report);
    }
    let updated = apply_edits(&text, edits);
    let verify_text = updated.as_str();
    for target in &report.targets
    {
        if target.current != target.proposed
            && current_launch_option(verify_text, &target.app_id).unwrap_or_default()
                != target.proposed
        {
            return Err(AppError::Tool(format!(
                "launch-option verification failed for app {}",
                target.app_id
            )));
        }
    }
    let backup = backup_localconfig(&paths.localconfig, &paths.backup_dir)?;
    write_text_atomic(&paths.localconfig, &updated)?;
    record.version = 1;
    record.localconfig = paths.localconfig.display().to_string();
    write_steam_intercept_record(&record_path, &record)?;
    let mut report = report;
    report.backup = Some(backup.display().to_string());
    return Ok(report);
}

struct SteamPaths
{
    steam_root: PathBuf,
    account: String,
    localconfig: PathBuf,
    record_path: PathBuf,
    backup_dir: PathBuf,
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
    return Ok(SteamPaths {
        steam_root,
        account,
        localconfig,
        record_path: base.join("steam-launch-options.json"),
        backup_dir: base.join("steam-backups"),
    });
}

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

fn quoted_key(line: &str) -> Option<&str>
{
    let rest = line.strip_prefix('"')?;
    let end = rest.find('"')?;
    return Some(&rest[..end]);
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
    let backups = localconfig_backups(&paths.backup_dir);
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
    {
        return false;
    }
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

/// Decode one backslash escape and append it, advancing past the escaped byte.
fn push_escaped_char(bytes: &[u8], index: &mut usize, value: &mut String) -> Result<(), AppError>
{
    *index += 1;
    let escaped = *bytes.get(*index).ok_or_else(|| {
        AppError::Usage("unterminated escape in Steam config".to_string())
    })?;
    value.push(match escaped
    {
        b'n' => '\n',
        b't' => '\t',
        b'r' => '\r',
        b'\\' => '\\',
        b'"' => '"',
        other => other as char,
    });
    *index += 1;
    return Ok(());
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
            b'\\' => push_escaped_char(bytes, index, &mut value)?,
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

fn quote_vdf(value: &str) -> String
{
    let mut quoted = String::from("\"");
    for character in value.chars()
    {
        match character
        {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    return quoted;
}

#[derive(Default)]
struct LaunchOptionLocation
{
    value: Option<(usize, usize)>,
    property_start: Option<usize>,
    app_open: Option<usize>,
    apps_close: Option<usize>,
}

fn locate_launch_option(
    text: &str,
    app_id: &str,
) -> Result<LaunchOptionLocation, AppError>
{
    let tokens = tokenize_vdf(text)?;
    let mut location = LaunchOptionLocation::default();
    let mut index = 0;
    let mut root_path: Vec<String> = Vec::new();
    if let Some(root) = tokens.first()
        && root.kind == VdfTokenKind::Str
    {
        root_path.push(root.value.clone());
        index = 1;
    }
    let base = [
        "UserLocalConfigStore",
        "Software",
        "Valve",
        "Steam",
        "apps",
    ];
    let target: Vec<String> = base
        .iter()
        .map(|part| part.to_string())
        .chain(std::iter::once(app_id.to_string()))
        .collect();
    let apps_path: Vec<String> = base.iter().map(|part| part.to_string()).collect();
    parse_vdf_object(
        &tokens,
        &mut index,
        VdfLocationContext {
            path: &mut root_path,
            target: &target,
            apps_path: &apps_path,
            location: &mut location,
        },
    )?;
    return Ok(location);
}

/// The VDF path being walked and the location it records into.
struct VdfLocationContext<'a>
{
    path: &'a mut Vec<String>,
    target: &'a [String],
    apps_path: &'a [String],
    location: &'a mut LaunchOptionLocation,
}

fn parse_vdf_object(
    tokens: &[VdfToken],
    index: &mut usize,
    context: VdfLocationContext<'_>,
) -> Result<(), AppError>
{
    let VdfLocationContext {
        path,
        target,
        apps_path,
        location,
    } = context;
    let Some(open) = tokens.get(*index) else {
        return Err(AppError::Usage("truncated Steam config".to_string()));
    };
    if open.kind != VdfTokenKind::Open
    {
        return Err(AppError::Usage(format!(
            "expected `{{` in Steam config near byte {}",
            open.start
        )));
    }
    *index += 1;
    while let Some(token) = tokens.get(*index)
    {
        if token.kind == VdfTokenKind::Close
        {
            if path.as_slice() == apps_path
            {
                location.apps_close = Some(token.start);
            }
            *index += 1;
            return Ok(());
        }
        if token.kind != VdfTokenKind::Str && token.kind != VdfTokenKind::Bare
        {
            return Err(AppError::Usage(format!(
                "unexpected token in Steam config near byte {}",
                token.start
            )));
        }
        let key = token.value.clone();
        let key_start = token.start;
        *index += 1;
        let Some(next) = tokens.get(*index) else {
            return Err(AppError::Usage("truncated Steam config".to_string()));
        };
        if next.kind == VdfTokenKind::Open
        {
            path.push(key);
            if path.as_slice() == target
            {
                location.app_open = Some(next.start);
            }
            parse_vdf_object(
                tokens,
                index,
                VdfLocationContext {
                    path,
                    target,
                    apps_path,
                    location,
                },
            )?;
            path.pop();
            continue;
        }
        if next.kind == VdfTokenKind::Str || next.kind == VdfTokenKind::Bare
        {
            if path.as_slice() == target && key == "LaunchOptions"
            {
                location.value = Some((next.start, next.end));
                location.property_start = Some(key_start);
            }
            *index += 1;
            continue;
        }
        return Err(AppError::Usage(format!(
            "unexpected token in Steam config near byte {}",
            next.start
        )));
    }
    return Err(AppError::Usage("truncated Steam config object".to_string()));
}

pub(crate) fn current_launch_option(text: &str, app_id: &str) -> Option<String>
{
    let location = locate_launch_option(text, app_id).ok()?;
    let (start, end) = location.value?;
    let raw = text.get(start..end)?;
    let tokens = tokenize_vdf(raw).ok()?;
    return tokens.first().map(|token| token.value.clone());
}

/// Return the byte edit that sets one app's LaunchOptions value.
fn launch_option_edit(
    text: &str,
    app_id: &str,
    value: &str,
) -> Result<(usize, usize, String), AppError>
{
    let location = locate_launch_option(text, app_id)?;
    let quoted = quote_vdf(value);
    if let Some((start, end)) = location.value
    {
        return Ok((start, end, quoted));
    }
    if let Some(open) = location.app_open
    {
        let indent = line_indent(text, open);
        let insertion = format!("\n{indent}\t\"LaunchOptions\"\t\t{quoted}");
        return Ok((open + 1, open + 1, insertion));
    }
    if let Some(close) = location.apps_close
    {
        let indent = line_indent(text, close);
        let insertion = format!(
            "\n{indent}\t\"{app_id}\"\n{indent}\t{{\n{indent}\t\t\"LaunchOptions\"\t\t{quoted}\n{indent}\t}}"
        );
        return Ok((close, close, insertion));
    }
    return Err(AppError::Usage(format!(
        "Steam config has no apps section for app {app_id}; launch the game once so Steam \
         creates it"
    )));
}

/// Remove the whole `LaunchOptions` property line when the key did not exist
/// before installation.
fn launch_option_removal_edit(
    text: &str,
    app_id: &str,
) -> Result<Option<(usize, usize, String)>, AppError>
{
    let location = locate_launch_option(text, app_id)?;
    let Some(property_start) = location.property_start else {
        return Ok(None);
    };
    let line_start = text[..property_start]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let line_end = text[property_start..]
        .find('\n')
        .map(|index| property_start + index + 1)
        .unwrap_or(text.len());
    return Ok(Some((line_start, line_end, String::new())));
}

fn line_indent(text: &str, offset: usize) -> String
{
    let line_start = text[..offset].rfind('\n').map(|index| index + 1).unwrap_or(0);
    return text[line_start..offset]
        .chars()
        .take_while(|character| *character == '\t' || *character == ' ')
        .collect();
}

fn apply_edits(text: &str, mut edits: Vec<(usize, usize, String)>) -> String
{
    edits.sort_by_key(|edit| std::cmp::Reverse(edit.0));
    let mut updated = text.to_string();
    for (start, end, replacement) in edits
    {
        updated.replace_range(start..end, &replacement);
    }
    return updated;
}

#[cfg(test)]
mod tests
{
    use super::*;

    const FIXTURE: &str = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"9480\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"Playtime\"\t\t\"1\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n\t\"apps\"\n\t{\n\t\t\"9480\"\n\t\t{\n\t\t\t\"LaunchOptions\"\t\t\"do not touch\"\n\t\t}\n\t}\n}\n";

    #[test]
    fn edits_only_the_steam_apps_block()
    {
        let updated = apply_edits(
            FIXTURE,
            vec![launch_option_edit(FIXTURE, "9480", "\"shim\" -- %command%").expect("edit")],
        );
        assert!(updated.contains("\"LaunchOptions\"\t\t\"\\\"shim\\\" -- %command%\""));
        assert!(updated.contains("\"do not touch\""));
        assert_eq!(
            current_launch_option(&updated, "9480").as_deref(),
            Some("\"shim\" -- %command%")
        );
    }

    #[test]
    fn inserts_a_missing_launch_options_value()
    {
        let text = FIXTURE.replace("\"LaunchOptions\"\t\t\"do not touch\"", "\"Other\"\t\t\"1\"");
        let updated =
            apply_edits(&text, vec![launch_option_edit(&text, "9480", "x").expect("edit")]);
        assert_eq!(current_launch_option(&updated, "9480").as_deref(), Some("x"));
    }

    #[test]
    fn composes_a_quoted_forward_slash_option()
    {
        let value = compose_steam_launch_option(
            Path::new(r"C:\Tools\shim.exe"),
            Path::new(r"C:\Tools\manager.exe"),
            Path::new(r"F:\Games\GTAIV"),
            "GTA IV",
        );
        assert!(value.starts_with("\"C:/Tools/shim.exe\""));
        assert!(value.ends_with("-- %command%"));
    }

    #[test]
    fn account_conversion_uses_the_steam_id_base()
    {
        let text = "\"users\"\n{\n\t\"76561198127147130\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n";
        assert_eq!(
            most_recent_account_from_loginusers(text).as_deref(),
            Some("166881402")
        );
    }
}
