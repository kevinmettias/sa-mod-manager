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
        steam_running: steam_process_running(),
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
    let running = steam_process_running();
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
        let had_value = locate_launch_option(&text, &app.app_id)?
            .value
            .is_some();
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
