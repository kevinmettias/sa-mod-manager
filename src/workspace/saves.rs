use crate::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// Distinguishes snapshots taken in the same second (for example the automatic
/// pre-restore safety snapshot and the snapshot it is restoring).
static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);

fn snapshot_id(profile: &str, created_unix: u64) -> String
{
    let sequence = SNAPSHOT_COUNTER.fetch_add(1, Ordering::Relaxed);
    return format!(
        "save-{}-{created_unix}-{}-{sequence}",
        safe_name(profile),
        std::process::id()
    );
}

/// Per-run overrides supplied by CLI flags.
#[derive(Clone, Debug, Default)]
pub(crate) struct SavePolicyOverrides
{
    pub(crate) mode: Option<SaveBackupMode>,
    pub(crate) save_root: Option<PathBuf>,
    pub(crate) backup_dir: Option<PathBuf>,
    pub(crate) retention: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct SavePolicyFile
{
    mode: Option<SaveBackupMode>,
    save_root: Option<PathBuf>,
    backup_dir: Option<PathBuf>,
    retention: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveFile
{
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) mtime_unix: u64,
    pub(crate) slot: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SnapshotFile
{
    pub(crate) name: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
    pub(crate) mtime_unix: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSnapshot
{
    pub(crate) version: u32,
    pub(crate) id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    pub(crate) reason: String,
    pub(crate) directory: String,
    pub(crate) files: Vec<SnapshotFile>,
    pub(crate) total_bytes: u64,
}

/// Resolve the effective policy field by field: CLI > profile > config > default.
pub(crate) fn resolve_save_policy(
    game_root: &Path,
    profile_name: &str,
    overrides: &SavePolicyOverrides,
) -> ResolvedSavePolicy
{
    let mut policy = crate::settings::configured_save_policy();
    if let Some(file) = profile_save_policy(game_root, profile_name)
    {
        apply_policy_file(&mut policy, &file);
    }
    if let Some(mode) = overrides.mode
    {
        policy.mode = mode;
    }
    if let Some(root) = &overrides.save_root
    {
        policy.save_root = Some(root.clone());
    }
    if let Some(dir) = &overrides.backup_dir
    {
        policy.backup_dir = Some(dir.clone());
    }
    if let Some(retention) = overrides.retention
    {
        policy.retention = Some(retention);
    }
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    // An EFLC-bound profile prefers the standalone EFLC save folder.
    let variant = crate::settings::selected_variant()
        .map(str::to_string)
        .or_else(|| profile_variant(game_root, profile_name).ok().flatten());
    let backup_dir = policy
        .backup_dir
        .clone()
        .unwrap_or_else(|| state_directory(game_root).join("save-backups"));
    let retention = policy.retention.unwrap_or(10).clamp(1, 100);
    return ResolvedSavePolicy {
        adapter,
        mode: policy.mode,
        save_root: policy.save_root.clone().or_else(|| {
            discover_save_root_for_variant(adapter, variant.as_deref(), None).ok()
        }),
        backup_dir,
        retention,
    };
}

fn apply_policy_file(policy: &mut SavePolicy, file: &SavePolicyFile)
{
    if let Some(mode) = file.mode
    {
        policy.mode = mode;
    }
    if file.save_root.is_some()
    {
        policy.save_root = file.save_root.clone();
    }
    if file.backup_dir.is_some()
    {
        policy.backup_dir = file.backup_dir.clone();
    }
    if let Some(retention) = file.retention
    {
        policy.retention = Some(retention);
    }
}

/// Persist a profile-level save policy (stored in the profile's `extra` map).
/// `None` fields fall back to the global config/defaults.
pub(crate) fn set_profile_save_policy(
    game_root: &Path,
    profile_name: &str,
    policy: &SavePolicyOverrides,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    if policy.mode.is_none()
        && policy.save_root.is_none()
        && policy.backup_dir.is_none()
        && policy.retention.is_none()
    {
        profile.extra.remove("save_policy");
        return write_profile_json(game_root, &profile);
    }
    let mut object = serde_json::Map::new();
    if let Some(mode) = policy.mode
    {
        object.insert(
            "mode".to_string(),
            serde_json::Value::String(mode.label().to_string()),
        );
    }
    if let Some(root) = &policy.save_root
    {
        object.insert(
            "save_root".to_string(),
            serde_json::Value::String(root.display().to_string()),
        );
    }
    if let Some(dir) = &policy.backup_dir
    {
        object.insert(
            "backup_dir".to_string(),
            serde_json::Value::String(dir.display().to_string()),
        );
    }
    if let Some(retention) = policy.retention
    {
        object.insert(
            "retention".to_string(),
            serde_json::Value::Number(retention.into()),
        );
    }
    profile
        .extra
        .insert("save_policy".to_string(), serde_json::Value::Object(object));
    return write_profile_json(game_root, &profile);
}

fn profile_save_policy(game_root: &Path, profile_name: &str) -> Option<SavePolicyFile>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path).ok()?;
    let value = profile.extra.get("save_policy")?;
    return serde_json::from_value(value.clone()).ok();
}

/// Find the save root for a specific adapter, or `GTA San Andreas User Files`
/// when no adapter is known. Explicit wins; otherwise check the
/// OneDrive/Documents locations this machine actually uses, preferring one that
/// already contains a save. Returns an error only when nothing exists.
pub(crate) fn discover_save_root_for_adapter(
    adapter: Option<GameAdapterId>,
    explicit: Option<&Path>,
) -> Result<PathBuf, AppError>
{
    return discover_save_root_for_variant(adapter, None, explicit);
}

/// Same discovery, but an `eflc` variant prefers `Rockstar Games\EFLC` over the
/// GTA IV folder when both exist (standalone Episodes installs keep their own).
pub(crate) fn discover_save_root_for_variant(
    adapter: Option<GameAdapterId>,
    variant: Option<&str>,
    explicit: Option<&Path>,
) -> Result<PathBuf, AppError>
{
    if let Some(root) = explicit
    {
        return Ok(root.to_path_buf());
    }
    let prefer_eflc = adapter == Some(GameAdapterId::GtaIv)
        && variant
            .map(|id| id.eq_ignore_ascii_case("eflc"))
            .unwrap_or(false);
    let candidates = ordered_save_candidates(adapter, prefer_eflc);
    let with_saves: Vec<&PathBuf> = candidates
        .iter()
        .filter(|candidate| candidate.is_dir())
        .filter(|candidate| {
            scan_saves_for_adapter(candidate, adapter)
                .map(|saves| !saves.is_empty())
                .unwrap_or(false)
        })
        .collect();
    if let Some(first) = with_saves.first()
    {
        if with_saves.len() > 1
        {
            log_warn!(
                "several save folders contain saves ({}); using {} — set save_root to choose",
                with_saves
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                first.display()
            );
        }
        return Ok((*first).clone());
    }
    if let Some(existing) = candidates.iter().find(|candidate| candidate.is_dir())
    {
        return Ok(existing.clone());
    }
    return Err(AppError::Usage(
        "could not find the game's save folder (the game may not have been launched yet); set save_root in the config or pass --save-root"
            .to_string(),
    ));
}

fn ordered_save_candidates(adapter: Option<GameAdapterId>, prefer_eflc: bool) -> Vec<PathBuf>
{
    let mut candidates = save_root_candidates(adapter);
    if prefer_eflc
    {
        candidates.sort_by_key(|path| {
            !path
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with("eflc")
        });
    }
    return candidates;
}

fn save_root_candidates(adapter: Option<GameAdapterId>) -> Vec<PathBuf>
{
    let mut candidates = Vec::new();
    let profile = env::var_os("USERPROFILE").map(PathBuf::from);
    let mut add = |relative: &[&str]| {
        if let Some(profile) = &profile
        {
            let mut path = profile.join("OneDrive").join("Documents");
            for segment in relative
            {
                path = path.join(segment);
            }
            candidates.push(path);
            let mut path = profile.join("Documents");
            for segment in relative
            {
                path = path.join(segment);
            }
            candidates.push(path);
        }
        for key in ["OneDrive", "OneDriveConsumer"]
        {
            if let Some(root) = env::var_os(key)
            {
                let mut path = PathBuf::from(root).join("Documents");
                for segment in relative
                {
                    path = path.join(segment);
                }
                candidates.push(path);
            }
        }
    };
    let mut sr2_local = false;
    let mut steam_app_id: Option<&str> = None;
    match adapter
    {
        Some(GameAdapterId::GtaIv) =>
        {
            add(&["Rockstar Games", "GTA IV"]);
            // Episodes from Liberty City keeps its own profile folder.
            add(&["Rockstar Games", "EFLC"]);
        }
        Some(GameAdapterId::GtaV) => add(&["Rockstar Games", "GTA V"]),
        Some(GameAdapterId::SaintsRow2) =>
        {
            // SR2 keeps saves and settings beside its local game data.
            sr2_local = true;
            add(&["My Games", "Saints Row 2"]);
        }
        Some(GameAdapterId::SaintsRow3) =>
        {
            // SR3 stores saves in Steam cloud; keep a Documents fallback.
            steam_app_id = Some("55230");
            add(&["My Games", "Saints Row The Third"]);
        }
        Some(GameAdapterId::SaintsRow3Remastered) =>
        {
            // Remastered saves live in Steam cloud under app id 978300.
            steam_app_id = Some("978300");
            add(&["My Games", "Saints Row The Third Remastered"]);
        }
        Some(GameAdapterId::GtaSa) | None =>
        {
            add(&["GTA San Andreas User Files"]);
            add(&["Rockstar Games", "GTA IV"]);
        }
    }
    if let Some(app_id) = steam_app_id
    {
        let mut steam = steam_userdata_remote_candidates(app_id);
        steam.append(&mut candidates);
        candidates = steam;
    }
    if sr2_local
        && let Some(local) = env::var_os("LOCALAPPDATA")
    {
        // Preferred over the Documents fallback.
        candidates.insert(
            0,
            PathBuf::from(local)
                .join("THQ")
                .join("Saints Row 2"),
        );
    }
    // USERPROFILE\OneDrive and the OneDrive env var often resolve to the same
    // folder; deduplicate so the ambiguity check does not warn about one path
    // offered twice.
    let mut seen: BTreeSet<String> = BTreeSet::new();
    candidates.retain(|path| {
        seen.insert(
            path.to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase(),
        )
    });
    return candidates;
}

/// Steam cloud save folders for one app id: `<Steam>\userdata\<uid>\<app>\remote`.
/// Steam keeps userdata beside the client even when games live on other drives,
/// so the usual install locations are probed; only folders that exist are
/// returned.
fn steam_userdata_remote_candidates(app_id: &str) -> Vec<PathBuf>
{
    let mut paths = Vec::new();
    for key in ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432", "LOCALAPPDATA"]
    {
        let Some(root) = env::var_os(key) else {
            continue;
        };
        let userdata = PathBuf::from(root).join("Steam").join("userdata");
        let Ok(entries) = fs::read_dir(&userdata) else {
            continue;
        };
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_digit())
            {
                continue;
            }
            let remote = entry.path().join(app_id).join("remote");
            if remote.is_dir()
            {
                paths.push(remote);
            }
        }
    }
    return paths;
}

/// Save slots under `root` (`GTASAsf*.b`), sorted by name.
pub(crate) fn scan_saves(root: &Path) -> Result<Vec<SaveFile>, AppError>
{
    let entries = fs::read_dir(root)
        .with_context(|| format!("read save directory {}", root.display()))?;
    let mut saves = Vec::new();
    for entry in entries
    {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_save_slot_name(&name)
        {
            continue;
        }
        let path = entry.path();
        let metadata = entry.metadata()?;
        saves.push(SaveFile {
            slot: save_slot(&name),
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.name.cmp(&right.name));
    return Ok(saves);
}

pub(crate) fn scan_saves_for_adapter(
    root: &Path,
    adapter: Option<GameAdapterId>,
) -> Result<Vec<SaveFile>, AppError>
{
    match adapter
    {
        Some(GameAdapterId::GtaIv) => return scan_rstar_saves(root, "sgta4"),
        Some(GameAdapterId::GtaV) => return scan_rstar_saves(root, "sgta5"),
        Some(GameAdapterId::SaintsRow2) => return scan_saints_row2_saves(root),
        Some(GameAdapterId::SaintsRow3) | Some(GameAdapterId::SaintsRow3Remastered) => {
            return scan_saints_row3_saves(root)
        }
        _ => {}
    }
    return scan_saves(root);
}

/// Saints Row 3/Remastered saves are `*.sr3s_pc` (Remastered) or `*.sr3s`
/// files inside the Steam cloud `remote` folder.
fn scan_saints_row3_saves(root: &Path) -> Result<Vec<SaveFile>, AppError>
{
    let files = collect_files_recursive(root)?;
    let mut saves = Vec::new();
    for path in files
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".sr3s_pc") || lower.ends_with(".sr3s"))
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: None,
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

/// Saints Row 2 saves are `*.bbsave` files beside `profile.dat`/`settings.dat`
/// under `%LOCALAPPDATA%\THQ\Saints Row 2`.
fn scan_saints_row2_saves(root: &Path) -> Result<Vec<SaveFile>, AppError>
{
    let files = collect_files_recursive(root)?;
    let mut saves = Vec::new();
    for path in files
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if !name.to_ascii_lowercase().ends_with(".bbsave")
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: None,
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

/// Rockstar profile saves: `SGTA4xx` (GTA IV/EFLC) and `SGTA5xxx` (GTA V) live
/// under `Profiles/<id>/`, so the scan is recursive.
fn scan_rstar_saves(root: &Path, prefix: &str) -> Result<Vec<SaveFile>, AppError>
{
    let files = collect_files_recursive(root)?;
    let mut saves = Vec::new();
    for path in files
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if !is_rstar_save_name(&name, prefix)
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: rstar_save_slot(&name, prefix),
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

fn is_rstar_save_name(name: &str, prefix: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower.starts_with(prefix)
        && lower.len() > prefix.len()
        && lower[prefix.len()..].chars().all(|c| c.is_ascii_digit());
}

fn rstar_save_slot(name: &str, prefix: &str) -> Option<u32>
{
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_prefix(prefix)?;
    return digits.parse::<u32>().ok();
}

fn is_save_slot_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower.starts_with("gtasasf") && lower.ends_with(".b");
}

fn save_slot(name: &str) -> Option<u32>
{
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_prefix("gtasasf")?.strip_suffix(".b")?;
    return digits.parse::<u32>().ok();
}

fn modified_unix(metadata: &fs::Metadata) -> u64
{
    return metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

/// Copy the save slots and settings files into a timestamped snapshot directory.
/// Never writes to the save directory. `Prompt` behaves as `Snapshot` for CLI and
/// background paths; an interactive UI should ask first.
pub(crate) fn snapshot_saves(
    game_root: &Path,
    profile_name: &str,
    policy: &ResolvedSavePolicy,
    reason: &str,
) -> Result<Option<SaveSnapshot>, AppError>
{
    if policy.mode == SaveBackupMode::Off
    {
        return Ok(None);
    }
    let Some(save_root) = &policy.save_root else {
        return Ok(None);
    };
    let files = snapshot_candidates_for_adapter(save_root, policy.adapter)?;
    if files.is_empty()
    {
        log_warn!("no save files found under {}", save_root.display());
        return Ok(None);
    }
    let created_unix = unix_now();
    let id = snapshot_id(profile_name, created_unix);
    let directory = policy.backup_dir.join(&id);
    fs::create_dir_all(&directory)?;
    let mut snapshot_files = Vec::new();
    let mut total_bytes = 0u64;
    for source in &files
    {
        let relative = source.strip_prefix(save_root).unwrap_or(source);
        let name = relative.to_string_lossy().replace('\\', "/");
        let destination = directory.join(relative);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, &destination)
            .with_context(|| format!("snapshot {} to {}", source.display(), destination.display()))?;
        let metadata = fs::metadata(source)?;
        let bytes = metadata.len();
        total_bytes = total_bytes.saturating_add(bytes);
        snapshot_files.push(SnapshotFile {
            name,
            bytes,
            sha256: sha256_file(source)?,
            mtime_unix: modified_unix(&metadata),
        });
    }
    let snapshot = SaveSnapshot {
        version: 1,
        id,
        created_unix,
        profile: profile_name.to_string(),
        reason: reason.to_string(),
        directory: directory.display().to_string(),
        files: snapshot_files,
        total_bytes,
    };
    write_snapshot_manifest(&snapshot)?;
    append_jsonl(
        &provenance_path(game_root, "saves.jsonl"),
        &serde_json::json!({
            "version": 1,
            "kind": "snapshot",
            "snapshot": snapshot.id,
            "profile": snapshot.profile,
            "reason": snapshot.reason,
            "created_unix": snapshot.created_unix,
            "directory": snapshot.directory,
            "files": snapshot.files.len(),
            "bytes": snapshot.total_bytes,
        }),
    )?;
    prune_snapshots(&policy.backup_dir, policy.retention)?;
    log_info!("save snapshot: {}", directory.display());
    return Ok(Some(snapshot));
}

fn snapshot_candidates_for_adapter(
    root: &Path,
    adapter: Option<GameAdapterId>,
) -> Result<Vec<PathBuf>, AppError>
{
    if adapter == Some(GameAdapterId::SaintsRow2)
    {
        let files = collect_files_recursive(root)?;
        return Ok(files
            .into_iter()
            .filter(|path| {
                let name = path
                    .file_name()
                    .and_then(OsStr::to_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                name.ends_with(".bbsave") || name == "profile.dat" || name == "settings.dat"
            })
            .collect());
    }
    if matches!(
        adapter,
        Some(GameAdapterId::SaintsRow3) | Some(GameAdapterId::SaintsRow3Remastered)
    )
    {
        let files = collect_files_recursive(root)?;
        return Ok(files
            .into_iter()
            .filter(|path| {
                let name = path
                    .file_name()
                    .and_then(OsStr::to_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                name.ends_with(".sr3s_pc") || name.ends_with(".sr3s")
            })
            .collect());
    }
    if matches!(
        adapter,
        Some(GameAdapterId::GtaIv) | Some(GameAdapterId::GtaV)
    )
    {
        let files = collect_files_recursive(root)?;
        return Ok(files
            .into_iter()
            .filter(|path| {
                // Normalize separators: Windows paths use `\`, and the save
                // folder is detected by its `Profiles/<id>` segment.
                let lower = path
                    .to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase();
                let name = path
                    .file_name()
                    .and_then(OsStr::to_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                return lower.contains("/profiles/") || name == "controlmap.dat";
            })
            .collect());
    }
    return snapshot_candidates(root);
}

fn snapshot_candidates(root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let entries = fs::read_dir(root)
        .with_context(|| format!("read save directory {}", root.display()))?;
    let mut files = Vec::new();
    for entry in entries
    {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        let selected = is_save_slot_name(&name)
            || lower == "gta_sa.set"
            || (lower.starts_with("gta_sa") && lower.ends_with(".set"))
            || (lower.starts_with("repairgtasaveextender") && lower.ends_with(".dat"));
        if selected && entry.metadata()?.is_file()
        {
            files.push(entry.path());
        }
    }
    files.sort();
    return Ok(files);
}

fn write_snapshot_manifest(snapshot: &SaveSnapshot) -> Result<(), AppError>
{
    let path = PathBuf::from(&snapshot.directory).join("snapshot.json");
    let mut text = serde_json::to_string_pretty(snapshot)
        .map_err(|err| AppError::Tool(format!("serialize save snapshot: {err}")))?;
    text.push('\n');
    fs::write(&path, text).with_context(|| format!("write {}", path.display()))?;
    return Ok(());
}

pub(crate) fn prune_save_snapshots(policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    return prune_snapshots(&policy.backup_dir, policy.retention);
}

fn prune_snapshots(root: &Path, retention: usize) -> Result<(), AppError>
{
    let Ok(entries) = fs::read_dir(root) else {
        return Ok(());
    };
    let mut snapshots: Vec<(u64, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let path = entry.path();
            let manifest = path.join("snapshot.json");
            let created = fs::read_to_string(manifest)
                .ok()
                .and_then(|text| serde_json::from_str::<SaveSnapshot>(&text).ok())
                .map(|snapshot| snapshot.created_unix)
                .unwrap_or(0);
            return Some((created, path));
        })
        .collect();
    snapshots.sort_by_key(|(created, _)| *created);
    let remove_count = snapshots.len().saturating_sub(retention);
    for (_, path) in snapshots.into_iter().take(remove_count)
    {
        if let Err(err) = fs::remove_dir_all(&path)
        {
            log_warn!("could not prune save snapshot {}: {err}", path.display());
        }
    }
    return Ok(());
}

/// Record the saves whose mtimes fall inside a run, once per save+mtime. Called
/// after the game exits, before rollback.
pub(crate) fn observe_saves_for_journal(
    game_root: &Path,
    journal: &Path,
) -> Result<(), AppError>
{
    let text = read_capped(journal, MAX_CONTROL_FILE_BYTES).ok();
    let Some(text) = text else {
        return Ok(());
    };
    let profile = journal_value(&text, "profile=").unwrap_or_else(|| "unknown".to_string());
    let started = journal_value(&text, "created_unix=")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let policy = resolve_save_policy(game_root, &profile, &SavePolicyOverrides::default());
    let Some(root) = policy.save_root else {
        return Ok(());
    };
    let saves = scan_saves_for_adapter(&root, policy.adapter)?;
    let path = provenance_path(game_root, "saves.jsonl");
    let existing = fs::read_to_string(&path).unwrap_or_default();
    for save in saves
    {
        if save.mtime_unix < started
        {
            continue;
        }
        let key = format!("\"save\":\"{}\"", json_escape(&save.name));
        let marker = format!("\"mtime_unix\":{}", save.mtime_unix);
        if existing.contains(&key) && existing.contains(&marker)
        {
            continue;
        }
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "observed",
                "save": save.name,
                "slot": save.slot,
                "size": save.size,
                "mtime_unix": save.mtime_unix,
                "profile": profile,
                "journal": journal.display().to_string(),
            }),
        )?;
    }
    return Ok(());
}

fn journal_value(text: &str, prefix: &str) -> Option<String>
{
    return text
        .lines()
        .find_map(|line| line.strip_prefix(prefix))
        .map(|value| unescape_value(value));
}

/// Read the provenance JSONL, newest last. Malformed lines are skipped.
pub(crate) fn save_history(game_root: &Path) -> Vec<serde_json::Value>
{
    let path = provenance_path(game_root, "saves.jsonl");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    return text
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .collect();
}

/// A recorded save→run provenance match.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveProfileRecord
{
    pub(crate) save: String,
    pub(crate) profile: String,
    pub(crate) journal: String,
    pub(crate) mtime_unix: u64,
    pub(crate) snapshot: Option<String>,
    pub(crate) mods_hash: Option<String>,
}

/// One archive whose modification time plausibly predates the save. This is
/// inference from timestamps, not a record of what the save actually saw.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ReconstructionCandidate
{
    pub(crate) archive: String,
    pub(crate) modified_unix: u64,
    pub(crate) delta_seconds: u64,
    pub(crate) confidence: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveReconstruction
{
    pub(crate) save: String,
    pub(crate) save_mtime_unix: u64,
    pub(crate) known_profile: Option<SaveProfileRecord>,
    pub(crate) candidates: Vec<ReconstructionCandidate>,
    /// Always true: candidates are timestamp inference, never a saved record.
    pub(crate) inference: bool,
}

/// The provenance record for a save, newest match wins. `query` may be a save
/// file name, a path, or a recorded path suffix.
pub(crate) fn profile_for_save(game_root: &Path, query: &str) -> Option<SaveProfileRecord>
{
    let wanted = query.replace('\\', "/");
    let wanted_name = Path::new(&wanted)
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or(&wanted)
        .to_ascii_lowercase();
    let mut best: Option<SaveProfileRecord> = None;
    for value in save_history(game_root)
    {
        let Some(save) = value.get("save").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let save_normalized = save.replace('\\', "/");
        let save_name = Path::new(&save_normalized)
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or(&save_normalized)
            .to_ascii_lowercase();
        if save_name != wanted_name && !save_normalized.ends_with(&wanted)
        {
            continue;
        }
        let record = SaveProfileRecord {
            save: save.to_string(),
            profile: value
                .get("profile")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string(),
            journal: value
                .get("journal")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string(),
            mtime_unix: value
                .get("mtime_unix")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0),
            snapshot: value
                .get("snapshot")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            mods_hash: value
                .get("mods_hash")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
        };
        if best
            .as_ref()
            .map(|current| record.mtime_unix >= current.mtime_unix)
            .unwrap_or(true)
        {
            best = Some(record);
        }
    }
    return best;
}

/// Rank archives under `mod_roots` whose mtime is at or before the save's, by
/// closeness to the save time. Explicitly labeled inference.
pub(crate) fn reconstruct_save(
    game_root: &Path,
    query: &str,
    mod_roots: &[PathBuf],
) -> Result<SaveReconstruction, AppError>
{
    let known_profile = profile_for_save(game_root, query);
    let save_mtime = save_reference_mtime(query, known_profile.as_ref())?;
    let mut candidates = Vec::new();
    for root in mod_roots
    {
        let Ok(files) = collect_files_recursive(root) else {
            continue;
        };
        for file in files
        {
            let Some(extension) = file.extension().and_then(OsStr::to_str) else {
                continue;
            };
            if !matches!(
                extension.to_ascii_lowercase().as_str(),
                "zip" | "7z" | "rar" | "wrap"
            )
            {
                continue;
            }
            let Ok(metadata) = fs::metadata(&file) else {
                continue;
            };
            let modified_unix = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            if modified_unix > save_mtime + RECONSTRUCT_FUTURE_SLACK_SECONDS
            {
                continue;
            }
            let delta_seconds = save_mtime.saturating_sub(modified_unix);
            candidates.push(ReconstructionCandidate {
                archive: file.display().to_string(),
                modified_unix,
                delta_seconds,
                confidence: reconstruction_confidence(delta_seconds).to_string(),
            });
        }
    }
    candidates.sort_by(|left, right| {
        left.delta_seconds
            .cmp(&right.delta_seconds)
            .then_with(|| left.archive.cmp(&right.archive))
    });
    candidates.truncate(RECONSTRUCT_MAX_CANDIDATES);
    return Ok(SaveReconstruction {
        save: query.to_string(),
        save_mtime_unix: save_mtime,
        known_profile,
        candidates,
        inference: true,
    });
}

const RECONSTRUCT_FUTURE_SLACK_SECONDS: u64 = 5 * 60;
const RECONSTRUCT_MAX_CANDIDATES: usize = 50;
const RECONSTRUCT_HIGH_SECONDS: u64 = 6 * 60 * 60;
const RECONSTRUCT_MEDIUM_SECONDS: u64 = 48 * 60 * 60;

fn reconstruction_confidence(delta_seconds: u64) -> &'static str
{
    if delta_seconds <= RECONSTRUCT_HIGH_SECONDS
    {
        return "high";
    }
    if delta_seconds <= RECONSTRUCT_MEDIUM_SECONDS
    {
        return "medium";
    }
    return "low";
}

fn save_reference_mtime(
    query: &str,
    known: Option<&SaveProfileRecord>,
) -> Result<u64, AppError>
{
    if let Ok(metadata) = fs::metadata(query)
        && metadata.is_file()
    {
        let modified = metadata
            .modified()
            .map_err(|err| AppError::Tool(format!("read save mtime: {err}")))?;
        return Ok(modified
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0));
    }
    if let Some(record) = known
        && record.mtime_unix > 0
    {
        return Ok(record.mtime_unix);
    }
    return Err(AppError::Usage(format!(
        "save `{query}` is neither a file nor a recorded save; pass the save file path"
    )));
}

/// A snapshot directory as listed in the UI/CLI.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSnapshotSummary
{
    pub(crate) id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    pub(crate) directory: String,
}

/// Snapshots under `backup_dir`, newest first.
pub(crate) fn list_save_snapshots(backup_dir: &Path) -> Vec<SaveSnapshotSummary>
{
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return Vec::new();
    };
    let mut snapshots: Vec<SaveSnapshotSummary> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let path = entry.path();
            let text = fs::read_to_string(path.join("snapshot.json")).ok()?;
            let snapshot: SaveSnapshot = serde_json::from_str(&text).ok()?;
            Some(SaveSnapshotSummary {
                id: snapshot.id,
                created_unix: snapshot.created_unix,
                profile: snapshot.profile,
                files: snapshot.files.len(),
                bytes: snapshot.total_bytes,
                directory: path.display().to_string(),
            })
        })
        .collect();
    snapshots.sort_by(|left, right| right.created_unix.cmp(&left.created_unix));
    return snapshots;
}

/// Result of restoring one snapshot.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveRestoreResult
{
    pub(crate) snapshot: String,
    pub(crate) restored: usize,
    pub(crate) safety_snapshot: Option<String>,
}

/// Restore a named snapshot (directory name or full path) into the save root.
/// Refuses when a live save is newer than the snapshot unless `force`.
pub(crate) fn restore_save_snapshot(
    game_root: &Path,
    policy: &ResolvedSavePolicy,
    selector: &str,
    force: bool,
) -> Result<SaveRestoreResult, AppError>
{
    let Some(save_root) = &policy.save_root else {
        return Err(AppError::Usage(
            "no save root resolved; set save_root or pass --save-root".to_string(),
        ));
    };
    let path = Path::new(selector);
    let directory = if path.is_dir() {
        path.to_path_buf()
    } else {
        policy.backup_dir.join(selector)
    };
    let manifest_path = directory.join("snapshot.json");
    let text = read_capped(&manifest_path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read snapshot {}", manifest_path.display()))?;
    let snapshot: SaveSnapshot = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid snapshot manifest: {err}")))?;

    // Verify every snapshot file before changing anything: a corrupt or missing
    // snapshot must never partially overwrite the live saves.
    let mut damaged = Vec::new();
    for file in &snapshot.files
    {
        let source = directory.join(&file.name);
        if !source.is_file()
        {
            damaged.push(format!("{} (missing)", file.name));
            continue;
        }
        let actual = sha256_file(&source)?;
        if !actual.eq_ignore_ascii_case(&file.sha256)
        {
            damaged.push(format!("{} (hash mismatch)", file.name));
        }
    }
    if !damaged.is_empty()
    {
        return Err(AppError::Tool(format!(
            "snapshot {} is damaged; refusing to restore: {}",
            snapshot.id,
            damaged.join(", ")
        )));
    }

    if !force
    {
        for file in &snapshot.files
        {
            let live = save_root.join(&file.name);
            let Ok(metadata) = fs::metadata(&live) else {
                continue;
            };
            let live_mtime = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            if live_mtime > snapshot.created_unix
            {
                return Err(AppError::Usage(format!(
                    "save `{}` is newer than snapshot {}; stop the game and pass --force to overwrite it",
                    file.name, snapshot.id
                )));
            }
        }
    }

    // Keep a safety copy of whatever is live right now before overwriting it.
    let safety = snapshot_saves(game_root, &snapshot.profile, policy, "pre-restore")
        .ok()
        .flatten()
        .map(|snapshot| snapshot.id);
    let mut restored = 0;
    for file in &snapshot.files
    {
        let source = directory.join(&file.name);
        if !source.is_file()
        {
            continue;
        }
        let destination = save_root.join(&file.name);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&source, &destination).with_context(|| {
            format!(
                "restore {} to {}",
                source.display(),
                destination.display()
            )
        })?;
        restored += 1;
    }
    append_jsonl(
        &provenance_path(game_root, "restores.jsonl"),
        &serde_json::json!({
            "version": 1,
            "snapshot": snapshot.id,
            "profile": snapshot.profile,
            "restored": restored,
            "safety_snapshot": safety,
            "restored_unix": unix_now(),
        }),
    )?;
    return Ok(SaveRestoreResult {
        snapshot: snapshot.id,
        restored,
        safety_snapshot: safety,
    });
}

/// Record the current save files for a profile without a run. This makes a
/// manual launch (followed by `saves record`) answerable by `profile-for-save`.
pub(crate) fn record_current_saves(
    game_root: &Path,
    profile: &str,
    policy: &ResolvedSavePolicy,
) -> Result<usize, AppError>
{
    let Some(save_root) = &policy.save_root else {
        return Err(AppError::Usage(
            "no save root resolved; set save_root or pass --save-root".to_string(),
        ));
    };
    let saves = scan_saves_for_adapter(save_root, policy.adapter)?;
    let path = provenance_path(game_root, "saves.jsonl");
    let mut recorded = 0;
    for save in saves
    {
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "recorded",
                "save": save.name,
                "slot": save.slot,
                "size": save.size,
                "mtime_unix": save.mtime_unix,
                "profile": profile,
                "journal": "",
            }),
        )?;
        recorded += 1;
    }
    return Ok(recorded);
}

fn provenance_path(game_root: &Path, name: &str) -> PathBuf
{
    return state_directory(game_root).join("provenance").join(name);
}

fn append_jsonl(path: &Path, value: &serde_json::Value) -> Result<(), AppError>
{
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open {}", path.display()))?;
    let line = serde_json::to_string(value)
        .map_err(|err| AppError::Tool(format!("serialize provenance: {err}")))?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn scans_save_slots_and_ignores_other_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("GTASAsf2.b"), b"save")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("notes.txt"), b"x")
            .expect("the test fixture is created before this assertion reads it");

        let saves = scan_saves(&root).expect("scan the fixture");
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].name, "GTASAsf2.b");
        assert_eq!(saves[0].slot, Some(2));

        fs::remove_dir_all(&root).expect("remove the test fixture");
    }

    #[test]
    fn snapshots_are_copied_and_pruned_to_retention()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-snap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let backup_root = root.join("backups");
        fs::create_dir_all(&save_root).expect("the test fixture is created before this assertion reads it");
        fs::write(save_root.join("GTASAsf1.b"), b"slot one")
            .expect("the test fixture is created before this assertion reads it");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: backup_root.clone(),
            retention: 1,
        };

        let first = snapshot_saves(&root, "default", &policy, "test")
            .expect("snapshot the fixture")
            .expect("a snapshot is expected");
        assert_eq!(first.files.len(), 1);
        assert!(PathBuf::from(&first.directory).join("snapshot.json").exists());
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let second = snapshot_saves(&root, "default", &policy, "test")
            .expect("snapshot again")
            .expect("a snapshot is expected");
        assert_ne!(first.id, second.id);
        assert!(!PathBuf::from(&first.directory).exists(), "retention keeps the newest");
        assert!(PathBuf::from(&second.directory).exists());
        let listed = list_save_snapshots(&backup_root);
        assert_eq!(listed.len(), 1, "retention leaves one snapshot to list");
        assert_eq!(listed[0].id, second.id);

        fs::remove_dir_all(&root).expect("remove the test fixture");
    }

    #[test]
    fn save_profile_record_and_reconstruction_are_labelled_inference()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-reconstruct-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let provenance = state_directory(&root).join("provenance");
        fs::create_dir_all(&provenance).expect("create fixture");
        let archives = root.join("mods");
        fs::create_dir_all(&archives).expect("create fixture");
        fs::write(archives.join("old.zip"), b"zip").expect("write fixture");
        let now = unix_now();
        fs::write(
            provenance.join("saves.jsonl"),
            format!(
                "{{\"version\":1,\"save\":\"GTASAsf2.b\",\"mtime_unix\":{now},\"profile\":\"save-era\",\"journal\":\"run-x.journal\",\"snapshot\":null}}\n"
            ),
        )
        .expect("write fixture");

        let record = profile_for_save(&root, "GTASAsf2.b").expect("record matches");
        assert_eq!(record.profile, "save-era");

        let reconstruction =
            reconstruct_save(&root, "GTASAsf2.b", &[archives.clone()]).expect("reconstruct");
        assert!(reconstruction.inference);
        assert_eq!(reconstruction.save_mtime_unix, now);
        assert!(
            reconstruction
                .candidates
                .iter()
                .any(|candidate| candidate.archive.ends_with("old.zip"))
        );
        assert!(
            reconstruction
                .candidates
                .iter()
                .all(|candidate| candidate.confidence == "high")
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn save_candidates_are_deduplicated()
    {
        let candidates = ordered_save_candidates(Some(GameAdapterId::GtaV), false);
        if candidates.is_empty()
        {
            return;
        }
        let mut unique: Vec<String> = candidates
            .iter()
            .map(|path| {
                path.to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase()
            })
            .collect();
        let total = unique.len();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), total, "duplicate candidate paths");
    }

    #[test]
    fn eflc_variant_prefers_the_eflc_save_folder()
    {
        let candidates = ordered_save_candidates(Some(GameAdapterId::GtaIv), true);
        if candidates.is_empty()
        {
            // No USERPROFILE on this platform; nothing to order.
            return;
        }
        assert!(candidates[0]
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with("eflc"));
        let default = ordered_save_candidates(Some(GameAdapterId::GtaIv), false);
        assert!(default[0]
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("gta iv"));
    }

    #[test]
    fn saints_row3_remastered_saves_are_found_in_steam_remote()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr3-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("sr3save_00.sr3s_pc"), b"one").expect("write fixture");
        fs::write(root.join("sr3save_01.sr3s_pc"), b"two").expect("write fixture");
        fs::write(root.join("savedir.sr3d_pc"), b"dir").expect("write fixture");

        let saves = scan_saves_for_adapter(&root, Some(GameAdapterId::SaintsRow3Remastered))
            .expect("scan");
        assert_eq!(saves.len(), 2);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn saints_row2_bbsave_saves_are_found()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr2-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("_100.bbsave"), b"one").expect("write fixture");
        fs::write(root.join("_101.bbsave"), b"two").expect("write fixture");
        fs::write(root.join("settings.dat"), b"settings").expect("write fixture");

        let saves = scan_saves_for_adapter(&root, Some(GameAdapterId::SaintsRow2))
            .expect("scan");
        assert_eq!(saves.len(), 2);
        assert!(saves.iter().all(|save| save.slot.is_none()));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn gta_v_saves_are_found_under_profiles()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-v-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = root.join("Profiles").join("abc123");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(profiles.join("SGTA50001"), b"save-one").expect("write fixture");
        fs::write(profiles.join("SGTA50002"), b"save-two").expect("write fixture");
        fs::write(profiles.join("cfg.dat"), b"settings").expect("write fixture");

        let saves = scan_saves_for_adapter(&root, Some(GameAdapterId::GtaV)).expect("scan");
        assert_eq!(saves.len(), 2);
        assert_eq!(saves[0].slot, Some(1));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn saints_row3_snapshots_restore_remote_saves()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr3-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("remote");
        fs::create_dir_all(&save_root).expect("create fixture");
        let save = save_root.join("sr3save_00.sr3s_pc");
        fs::write(&save, b"save-data").expect("write fixture");
        fs::write(save_root.join("savedir.sr3d_pc"), b"dir").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::SaintsRow3Remastered),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: 5,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a Saints Row 3 snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "sr3save_00.sr3s_pc"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, true).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn saints_row2_snapshots_restore_bbsave_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr2-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        fs::create_dir_all(&save_root).expect("create fixture");
        let save = save_root.join("_100.bbsave");
        fs::write(&save, b"save-data").expect("write fixture");
        fs::write(save_root.join("settings.dat"), b"settings").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::SaintsRow2),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: 5,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a Saints Row 2 snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "_100.bbsave"));
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "settings.dat"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, true).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn gta_v_snapshots_restore_profile_subfolders()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-v-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let profile_dir = save_root.join("Profiles").join("abc123");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        let save = profile_dir.join("SGTA50015");
        fs::write(&save, b"save-data").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::GtaV),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: 5,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a GTA V snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "Profiles/abc123/SGTA50015"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, true).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn gta_iv_snapshots_preserve_profile_subfolders()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-iv-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let profile_dir = save_root.join("Profiles").join("ABC123");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        let save = profile_dir.join("SGTA410");
        fs::write(&save, b"save-data").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::GtaIv),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: 5,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a GTA IV snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "Profiles/ABC123/SGTA410"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, true).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn restore_refuses_newer_saves_and_records_safety_snapshot()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-restore-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let backup_root = root.join("backups");
        fs::create_dir_all(&save_root).expect("create fixture");
        let save = save_root.join("GTASAsf1.b");
        fs::write(&save, b"original").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: backup_root.clone(),
            retention: 10,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a snapshot exists");
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(&save, b"newer").expect("write newer save");

        let refused = restore_save_snapshot(&root, &policy, &snapshot.id, false)
            .expect_err("newer save is protected");
        assert!(refused.to_string().contains("newer"));

        let restored = restore_save_snapshot(&root, &policy, &snapshot.id, true)
            .expect("forced restore");
        assert_eq!(restored.restored, 1);
        assert!(restored.safety_snapshot.is_some());
        assert_eq!(fs::read(&save).expect("read restored"), b"original");
        assert!(state_directory(&root).join("provenance").join("restores.jsonl").is_file());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn record_current_saves_makes_manual_launches_answerable()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-record-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        fs::create_dir_all(&save_root).expect("create fixture");
        fs::write(save_root.join("GTASAsf2.b"), b"save").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Off,
            save_root: Some(save_root),
            backup_dir: root.join("backups"),
            retention: 1,
        };
        let recorded = record_current_saves(&root, "manual-profile", &policy)
            .expect("record saves");
        assert_eq!(recorded, 1);
        let record = profile_for_save(&root, "GTASAsf2.b").expect("record is found");
        assert_eq!(record.profile, "manual-profile");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn damaged_snapshot_is_refused_before_overwriting()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-damaged-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let backup_root = root.join("backups");
        fs::create_dir_all(&save_root).expect("create fixture");
        let save = save_root.join("GTASAsf1.b");
        fs::write(&save, b"original").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: backup_root,
            retention: 10,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a snapshot exists");
        let stored = PathBuf::from(&snapshot.directory).join("GTASAsf1.b");
        fs::write(&stored, b"tampered").expect("tamper fixture");
        fs::write(&save, b"live").expect("write live");

        let err = restore_save_snapshot(&root, &policy, &snapshot.id, true)
            .expect_err("damaged snapshot is refused")
            .to_string();
        assert!(err.contains("damaged"));
        assert_eq!(fs::read(&save).expect("read live"), b"live");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn profile_save_policy_round_trips_and_clears()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-save-policy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        write_profile_json(
            &root,
            &ProfileJson {
                name: "p".to_string(),
                ..Default::default()
            },
        )
        .expect("write profile");
        let overrides = SavePolicyOverrides {
            mode: Some(SaveBackupMode::Prompt),
            save_root: Some(PathBuf::from("S:/Saves")),
            backup_dir: Some(PathBuf::from("B:/Backups")),
            retention: Some(3),
        };
        set_profile_save_policy(&root, "p", &overrides).expect("set policy");
        let profile = load_profile_for_edit(&root, "p").expect("read profile");
        let policy = profile
            .extra
            .get("save_policy")
            .expect("save policy stored");
        assert_eq!(
            policy.get("mode").and_then(serde_json::Value::as_str),
            Some("prompt")
        );
        assert_eq!(
            policy.get("retention").and_then(serde_json::Value::as_u64),
            Some(3)
        );
        set_profile_save_policy(&root, "p", &SavePolicyOverrides::default()).expect("clear");
        assert!(load_profile_for_edit(&root, "p")
            .expect("read profile")
            .extra
            .get("save_policy")
            .is_none());
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
