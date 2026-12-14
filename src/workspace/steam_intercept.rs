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

/// What one installed wrapper records about the options it replaced.
struct InstalledWrapper
{
    manager_owned: bool,
    current: String,
    had_value: bool,
    proposed: String,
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

fn steam_app_id_for_root(root: &Path) -> Option<String>
{
    return super::steam::collect_steam_status(&[(String::new(), root.to_path_buf())])
        .into_iter()
        .next()
        .and_then(|status| status.app_id);
}

fn push_intercept_app(apps: &mut Vec<SteamInterceptApp>, app: SteamInterceptApp)
{
    if apps.iter().any(|known| known.app_id == app.app_id)
    {
        return;
    }
    apps.push(app);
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
        steam_running: is_steam_process_running(),
        dry_run: request.dry_run,
        backup: None,
        changed: 0,
        targets,
    });
}

/// Record `update` on an app that already has an entry. The owner replacing
/// the wrapper since it was recorded makes their options the ones a removal
/// gives back.
fn record_installed_wrapper(entry: &mut SteamInterceptRecordApp, update: InstalledWrapper)
{
    if !update.manager_owned
    {
        entry.previous = update.current;
        entry.had_value = update.had_value;
    }
    entry.installed = update.proposed;
}

fn forward_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}

/// Why writing `localconfig.vdf` for `action` is refused now, if it is. Steam
/// keeps the file in memory and rewrites it on exit, so a write while it runs
/// is undone; a removal also drops the record of the owner's own options, and
/// the next removal would clear them. A dry run writes nothing, and a file
/// named outright is not Steam's live one.
/// Whether Steam holds `localconfig.vdf` in memory right now.
#[derive(Clone, Copy)]
enum SteamRunState
{
    Running,
    Stopped,
}

impl SteamRunState
{
    fn is_running(self) -> bool
    {
        return matches!(self, SteamRunState::Running);
    }
}

fn steam_config_write_refusal(
    action: InterceptAction,
    steam: SteamRunState,
    request: &SteamInterceptRequest<'_>,
) -> Option<AppError>
{
    // condition-shape: allow: the operands enumerate the ways this wait or claim ends; that enumeration is the definition of the case, and a predicate name would restate it
    if !steam.is_running() || request.localconfig.is_some() || request.dry_run
    {
        return None;
    }
    let what = if action.is_install()
               {
        "installing"
               }
    else
               {
        "removing"
               };
    return Some(AppError::Usage(format!(
        "Steam is running; close Steam completely before {what} the launch prompt (Steam \
         rewrites localconfig.vdf on exit)"
    )));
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
    let running = is_steam_process_running();
    let steam = if running
    {
        SteamRunState::Running
    }
    else
    {
        SteamRunState::Stopped
    };
    if let Some(refusal) = steam_config_write_refusal(action, steam, request)
    {
        return Err(refusal);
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
    let mut record = read_account_record(&paths)?;
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut targets: Vec<SteamInterceptTarget> = Vec::new();
    for app in apps
    {
        let current = current_launch_option(&text, &app.app_id).unwrap_or_default();
        // Removal takes back only what the manager set: the wrapper it
        // recorded installing, or, with no record, a wrapper naming its own
        // shim. Other options are the owner's (set before the manager, or in
        // place of its wrapper since) and are left exactly as they are.
        let manager_owned = match record.apps.get(&app.app_id)
                            {
            Some(entry) => current == entry.installed,
            None => current.contains("%command%") && current.contains(&forward_path(request.shim)),
                            };
        let proposed = if install
                       {
            compose_steam_launch_option(
                request.shim,
                request.manager,
                Path::new(&app.game_root),
                &app.display_name,
            )
                       }
        else if manager_owned
                       {
            record
                .apps
                .get(&app.app_id)
                .map(|entry| entry.previous.clone())
                .unwrap_or_default()
                       }
        else
                       {
            current.clone()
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
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if install && current.contains("%command%") && !request.replace
        {
            return Err(AppError::Usage(format!(
                "app {} already has a %command% wrapper ({}); remove it or pass --replace",
                app.app_id, current
            )));
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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
        let previous_had_value = record
            .apps
            .get(&app.app_id)
            .map(|entry| entry.had_value)
            .unwrap_or(true);
        let remove_requested = !install && proposed.is_empty() && !previous_had_value;
        if remove_requested
        {
            let removal = launch_option_removal_edit(&text, &app.app_id)?;
            edits.extend(removal);
            record.apps.remove(&app.app_id);
            continue;
        }
        let edit = launch_option_edit(&text, &app.app_id, &proposed)?;
        edits.push(edit);
        if install
        {
            let had_value = locate_launch_option(&text, &app.app_id)?
                .value
                .is_some();
            if let Some(entry) = record.apps.get_mut(&app.app_id)
            {
                record_installed_wrapper(
                    entry,
                    InstalledWrapper {
                        manager_owned,
                        current,
                        had_value,
                        proposed,
                    },
                );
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
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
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
    /// The record and backups from before they were kept per account, when
    /// that shared record names this account's localconfig. Read, never
    /// written.
    legacy: Option<LegacySteamState>,
}

struct LegacySteamState
{
    record_path: PathBuf,
    backup_dir: PathBuf,
}

fn find_steam_client_root() -> Option<PathBuf>
{
    return super::steam::steam_client_roots()
        .into_iter()
        .find(|root| root.join("userdata").is_dir());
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

const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;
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
        .filter(|record| is_same_localconfig(&record.localconfig, &localconfig))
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

fn is_same_localconfig(recorded: &str, localconfig: &Path) -> bool
{
    let normalize = |text: &str| text.replace('\\', "/").to_ascii_lowercase();
    return !recorded.trim().is_empty() && normalize(recorded) == normalize(&localconfig.display().to_string());
}

fn is_steam_process_running() -> bool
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

pub(crate) fn current_launch_option(text: &str, app_id: &str) -> Option<String>
{
    let location = locate_launch_option(text, app_id).ok()?;
    let (start, end) = location.value?;
    let raw = text.get(start..end)?;
    let tokens = tokenize_vdf(raw).ok()?;
    return tokens.first().map(|token| token.value.clone());
}

#[derive(Default)]
struct LaunchOptionLocation
{
    value: Option<(usize, usize)>,
    property_start: Option<usize>,
    app_open: Option<usize>,
    apps_close: Option<usize>,
}

/// Return the byte edit that sets one app's LaunchOptions value.
fn launch_option_edit(
    text: &str,
    app_id: &str,
    value: &str,
) -> Result<(usize, usize, String), AppError>
{
    let location = locate_launch_option(text, app_id)?;
    if let Some((start, end)) = location.value
    {
        return Ok((start, end, quote_vdf(value)));
    }
    if let Some(open) = location.app_open
    {
        let indent = line_indent(text, open);
        let insertion = format!("\n{indent}\t\"LaunchOptions\"\t\t{}", quote_vdf(value));
        return Ok((open + 1, open + 1, insertion));
    }
    if let Some(close) = location.apps_close
    {
        let indent = line_indent(text, close);
        let insertion = format!(
            "\n{indent}\t\"{app_id}\"\n{indent}\t{{\n{indent}\t\t\"LaunchOptions\"\t\t{}\n{indent}\t}}",
            quote_vdf(value)
        );
        return Ok((close, close, insertion));
    }
    return Err(AppError::Usage(format!(
        "Steam config has no apps section for app {app_id}; launch the game once so Steam \
         creates it"
    )));
}

/// The VDF path being walked and the location it records into.
struct VdfLocationContext<'a>
{
    path: &'a mut Vec<String>,
    target: &'a [String],
    apps_path: &'a [String],
    location: &'a mut LaunchOptionLocation,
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

fn line_indent(text: &str, offset: usize) -> String
{
    let line_start = text[..offset].rfind('\n').map(|index| index + 1).unwrap_or(0);
    return text[line_start..offset]
        .chars()
        .take_while(|character| *character == '\t' || *character == ' ')
        .collect();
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
            if is_same_key_path(path, apps_path)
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
        *index += 1;
        let Some(next) = tokens.get(*index) else {
            return Err(AppError::Usage("truncated Steam config".to_string()));
        };
        if next.kind == VdfTokenKind::Open
        {
            path.push(key);
            if is_same_key_path(path, target)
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
            if is_same_key_path(path, target) && key.eq_ignore_ascii_case("LaunchOptions")
            {
                let key_start = token.start;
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

/// Whether two VDF key paths name the same object: Steam reads its keys
/// without regard to case (`apps` and `Apps` are one section).
fn is_same_key_path(path: &[String], other: &[String]) -> bool
{
    return path.len() == other.len() && path.iter().zip(other).all(|(left, right)| left.eq_ignore_ascii_case(right));
}

#[cfg(test)]
mod tests
{
    use super::*;

    const FIXTURE: &str = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"9480\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"Playtime\"\t\t\"1\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n\t\"apps\"\n\t{\n\t\t\"9480\"\n\t\t{\n\t\t\t\"LaunchOptions\"\t\t\"do not touch\"\n\t\t}\n\t}\n}\n";

    #[test]
    fn an_escaped_character_outside_ascii_is_read_whole()
    {
        // The tokenizer stepped one byte past a backslash, which lands inside
        // a character outside ASCII, and the next read of the text panicked:
        // a `localconfig.vdf` holding `\ö` (hand-edited, or written by another
        // tool) crashed every Steam launch-option status read.
        let text = "\"UserLocalConfigStore\"\n{\n\t\"note\"\t\"C:\\\u{f6}rg\"\n}\n";

        let read = std::panic::catch_unwind(|| tokenize_vdf(text));

        let tokens = read
            .fixture("the fixture config is readable")
            .fixture("the fixture config is well formed");
        assert!(tokens.iter().any(|token| token.value == "C:\u{f6}rg"), "{:?}", tokens.iter().map(|token| &token.value).collect::<Vec<_>>());
    }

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
    fn removing_the_launch_prompt_never_erases_launch_options_it_did_not_set()
    {
        // Removal restored each app's recorded previous options, or blanked
        // them when nothing was recorded, without checking that the current
        // options were the manager's. Run with no record (never installed,
        // or the record lost), it erased the owner's own launch options; run
        // after the owner had replaced the wrapper, it overwrote their newer
        // choice with the old one.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-steam-remove-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("steamapps").join("common").join("GTA San Andreas");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        std::fs::write(
            root.join("steamapps").join("appmanifest_12120.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"12120\"\n\t\"installdir\"\t\t\"GTA San Andreas\"\n}\n",
        )
        .expect("write manifest");
        let config = root.join("config");
        std::fs::create_dir_all(&config).expect("create fixture");
        let localconfig = config.join("localconfig.vdf");
        // Steam keeps per-app launch options under Software/Valve/Steam/apps.
        let with_options = |options: &str| {
            return format!(
                "\"UserLocalConfigStore\"\n{{\n\t\"Software\"\n\t{{\n\t\t\"Valve\"\n\t\t{{\n\t\t\t\"Steam\"\n\t\t\t{{\n\t\t\t\t\"apps\"\n\t\t\t\t{{\n\t\t\t\t\t\"12120\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"{options}\"\n\t\t\t\t\t}}\n\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n}}\n"
            );
        };
        let shim = root.join("shim.exe");
        std::fs::write(&shim, b"shim").expect("write fixture");
        let roots = vec![game.clone()];
        let request = |replace: bool| SteamInterceptRequest {
            game_roots: &roots,
            shim: &shim,
            manager: Path::new("manager.exe"),
            account: None,
            steam_root: None,
            localconfig: Some(&localconfig),
            replace,
            dry_run: false,
        };
        let options_now = || {
            let text = std::fs::read_to_string(&localconfig).expect("read localconfig");
            return current_launch_option(&text, "12120").unwrap_or_default();
        };

        // Never installed: the owner's own options stay.
        std::fs::write(&localconfig, with_options("-novid")).expect("write localconfig");
        let _ = remove_steam_intercept(&request(false));
        assert_eq!(options_now(), "-novid", "options the manager never set are kept");

        // Installed, then replaced by the owner: their newer choice stays.
        install_steam_intercept(&request(true))
            .fixture("the fixture install request succeeds");
        assert!(options_now().contains("%command%"), "the wrapper is installed");
        std::fs::write(&localconfig, with_options("-windowed")).expect("owner edits options");
        let _ = remove_steam_intercept(&request(false));
        assert_eq!(options_now(), "-windowed", "the owner's newer options are kept");

        // Installed again over options set since: removal gives those back.
        std::fs::write(&localconfig, with_options("-fresh")).expect("owner sets options");
        install_steam_intercept(&request(true)).expect("install again");
        remove_steam_intercept(&request(false))
            .fixture("the fixture removal request succeeds");
        assert_eq!(options_now(), "-fresh", "removal restores the options the install replaced");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }


    #[test]
    fn the_launch_prompt_is_not_removed_while_steam_runs()
    {
        // Steam keeps localconfig.vdf in memory and rewrites it on exit. An
        // install was refused while Steam ran, a removal was not: it dropped
        // the record of the owner's own launch options and wrote the file,
        // Steam put the wrapper back on exit, and the next removal, finding
        // no record, cleared the options the owner had before.
        let roots: Vec<PathBuf> = Vec::new();
        let request = |localconfig: Option<&'static Path>, dry_run: bool| SteamInterceptRequest {
            game_roots: &roots,
            shim: Path::new("shim.exe"),
            manager: Path::new("sa-mod-manager.exe"),
            account: None,
            steam_root: None,
            localconfig,
            replace: false,
            dry_run,
        };
        for action in the_launch_prompt_is_not_removed_while_steam_runs_cases()
        {
            assert!(
                steam_config_write_refusal(action, SteamRunState::Running, &request(None, false))
                .is_some(),
                "no write while Steam runs"
            );
            assert!(steam_config_write_refusal(action, SteamRunState::Stopped, &request(None, false))
                .is_none());
            assert!(
                steam_config_write_refusal(
                    action,
                    SteamRunState::Running,
                    &request(Some(Path::new("localconfig.vdf")), false),
                )
                    .is_none(),
                "a file named outright is not Steam's live one"
            );
            assert!(
                steam_config_write_refusal(action, SteamRunState::Running, &request(None, true))
                    .is_none(),
                "a dry run writes nothing"
            );
        }
    }


    /// Cases for `the_launch_prompt_is_not_removed_while_steam_runs`, declared apart from the logic that reads them.
    fn the_launch_prompt_is_not_removed_while_steam_runs_cases() -> Vec<InterceptAction>
    {
        return vec![InterceptAction::Remove, InterceptAction::Install];
    }
    #[test]
    fn each_steam_account_keeps_its_own_record_and_backups()
    {
        // Every account has its own localconfig.vdf, but the launch-option
        // record and the localconfig backups were one shared file and folder.
        // On a machine with two Steam accounts, restoring for one copied the
        // other's newer localconfig over it, and removal could hand back
        // options recorded for the other account.
        let steam_root = PathBuf::from("C:/Steam");
        let base = std::env::temp_dir().join(format!(
            "sa-mod-manager-steam-accounts-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        std::fs::create_dir_all(&base).expect("create fixture");
        let localconfig = |account: &str| {
            return steam_root.join("userdata").join(account).join("config").join("localconfig.vdf");
        };
        // The shared record from before records were per account names 111.
        std::fs::write(
            base.join("steam-launch-options.json"),
            serde_json::json!({"version": 1, "localconfig": localconfig("111").display().to_string(), "apps": {}}).to_string(),
        )
        .expect("write legacy record");
        let first = account_steam_paths(steam_root.clone(), "111".to_string(), localconfig("111"), &base);
        let second = account_steam_paths(steam_root.clone(), "222".to_string(), localconfig("222"), &base);

        assert_ne!(first.record_path, second.record_path, "each account has its own record");
        assert_ne!(first.backup_dir, second.backup_dir, "each account has its own backups");
        assert!(first.legacy.is_some(), "the account the shared record names keeps its old backups");
        assert!(second.legacy.is_none(), "another account never reads them");
        // Global state snapshots cover the per-account records by this name.
        assert!(
            first.record_path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with(STEAM_RECORD_PREFIX)),
            "{}",
            first.record_path.display()
        );
        std::fs::remove_dir_all(&base).expect("remove fixture");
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
#[cfg(test)]
mod restore_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn a_dry_run_restore_leaves_the_steam_config_alone()
    {
        // `steam intercept restore-backup --dry-run` passed the --yes gate as
        // a dry run, then copied the backup over localconfig.vdf: Steam lost
        // every change made since the backup while the user asked to look.
        let base = std::env::temp_dir().join(format!(
            "sa-mod-manager-steam-restore-dry-run-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let localconfig = base.join("config").join("localconfig.vdf");
        let backups = base.join("config").join("steam-backups");
        std::fs::create_dir_all(&backups).fixture("create fixture");
        std::fs::write(&localconfig, b"current Steam settings").fixture("write localconfig");
        let backup = backups.join("1700000000-localconfig.vdf");
        std::fs::write(&backup, b"older Steam settings").fixture("write backup");
        let hash = sha256_file(&backup).fixture("hash backup");
        std::fs::write(sidecar_path(&backup), hash).fixture("write sidecar");
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: Path::new("shim.exe"),
            manager: Path::new("sa-mod-manager.exe"),
            account: None,
            steam_root: None,
            localconfig: Some(&localconfig),
            replace: false,
            dry_run: true,
        };

        let chosen = restore_steam_intercept_backup(&request).fixture("preview the restore");

        assert_eq!(chosen, backup, "the preview names the backup a restore would use");
        assert_eq!(
            std::fs::read(&localconfig).fixture("read localconfig"),
            b"current Steam settings",
            "a dry run leaves Steam's config as it is"
        );
        assert!(!base.join("config").join("steam-launch-options.json").exists(), "and writes no record");
        std::fs::remove_dir_all(&base).fixture("remove fixture");
    }
}

#[cfg(test)]
mod key_case_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn a_steam_config_keyed_in_another_case_is_read_and_edited_in_place()
    {
        // Steam reads its KeyValues keys without regard to case, and
        // localconfig.vdf files carry `Apps`, `valve` or a hand-written
        // `launchoptions`. The locator compared keys exactly: such a file was
        // refused ("has no apps section ... launch the game once"), or a
        // second LaunchOptions was added beside the user's own.
        let text = "\"UserLocalConfigStore\"\n{\n\t\"software\"\n\t{\n\t\t\"valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"Apps\"\n\t\t\t\t{\n\t\t\t\t\t\"9480\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"launchoptions\"\t\t\"-windowed\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";

        assert_eq!(current_launch_option(text, "9480").as_deref(), Some("-windowed"));
        let edit = launch_option_edit(text, "9480", "shim -- %command%").fixture("the app is found");
        let updated = apply_edits(text, vec![edit]);
        assert_eq!(current_launch_option(&updated, "9480").as_deref(), Some("shim -- %command%"));
        assert_eq!(updated.to_ascii_lowercase().matches("launchoptions").count(), 1, "{updated}");
    }
}
