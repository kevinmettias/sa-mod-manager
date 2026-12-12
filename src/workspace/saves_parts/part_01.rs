use crate::prelude::*;

/// Snapshot retention defaults to ten and is bounded at one hundred.
const DEFAULT_SNAPSHOT_RETENTION: usize = 10;
const MAX_SNAPSHOT_RETENTION: usize = 100;
use crate::workspace::saves_reconstruction::{append_jsonl, provenance_path};
use super::saves_reconstruction::{is_save_slot_name, snapshot_candidates_for_adapter};
use std::sync::atomic::{AtomicU64, Ordering};

/// Distinguishes snapshots taken in the same second (for example the automatic
/// pre-restore safety snapshot and the snapshot it is restoring).
static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);

fn snapshot_id(profile: &str, created_unix: u64) -> String
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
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
    // A typed relative folder is the one it names now: a snapshot records the
    // save folder it read, and a restore read it again from anywhere.
    let backup_dir = crate::reporting::absolute_path(
        policy
            .backup_dir
            .clone()
            .unwrap_or_else(|| state_directory(game_root).join("save-backups")),
    );
    let retention = policy
        .retention
        .unwrap_or(DEFAULT_SNAPSHOT_RETENTION)
        .clamp(1, MAX_SNAPSHOT_RETENTION);
    return ResolvedSavePolicy {
        adapter,
        mode: policy.mode,
        save_root: policy
            .save_root
            .clone()
            .map(crate::reporting::absolute_path)
            .or_else(|| discover_save_root_for_variant(adapter, variant.as_deref(), None).ok()),
        backup_dir,
        retention,
    };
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
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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
    // Stored as the folders they name now: runs read them from any working
    // folder, where a relative one names another.
    if let Some(root) = &policy.save_root
    {
        object.insert(
            "save_root".to_string(),
            serde_json::Value::String(crate::reporting::absolute_path(root.clone()).display().to_string()),
        );
    }
    if let Some(dir) = &policy.backup_dir
    {
        object.insert(
            "backup_dir".to_string(),
            serde_json::Value::String(crate::reporting::absolute_path(dir.clone()).display().to_string()),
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
    let prefer_eflc = adapter
        .map(|adapter| adapter.save_folder_prefers_eflc(variant))
        .unwrap_or(false);
    let candidates = ordered_save_candidates(
        adapter,
        if prefer_eflc
        {
            EflcPreference::Prefer
        }
        else
        {
            EflcPreference::Ignore
        },
    );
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

/// Whether the EFLC save folder is preferred when both exist.
#[derive(Clone, Copy)]
enum EflcPreference
{
    Prefer,
    Ignore,
}

impl EflcPreference
{
    fn prefers(self) -> bool
    {
        return matches!(self, EflcPreference::Prefer);
    }
}

fn ordered_save_candidates(adapter: Option<GameAdapterId>, eflc: EflcPreference) -> Vec<PathBuf>
{
    let prefer_eflc = eflc.prefers();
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

/// The folders a user's Documents can be: the one Windows reports, the
/// profile's own and OneDrive's.
struct DocumentHomes
{
    /// The Documents folder Windows reports for the user.
    known: Option<PathBuf>,
    user_profile: Option<PathBuf>,
    onedrive: Vec<PathBuf>,
}

impl DocumentHomes
{
    fn current() -> Self
    {
        return Self {
            known: known_documents_folder(),
            user_profile: env::var_os("USERPROFILE").map(PathBuf::from),
            onedrive: ["OneDrive", "OneDriveConsumer"]
                .into_iter()
                .filter_map(env::var_os)
                .map(PathBuf::from)
                .collect(),
        };
    }

    /// Every Documents folder to search, most likely first.
    fn documents(&self) -> Vec<PathBuf>
    {
        let mut folders = Vec::new();
        // The game keeps its saves under the folder Windows reports, which
        // the owner can move anywhere (its Location tab, folder redirection).
        if let Some(known) = &self.known
        {
            folders.push(known.clone());
        }
        if let Some(profile) = &self.user_profile
        {
            folders.push(profile.join("OneDrive").join("Documents"));
            folders.push(profile.join("Documents"));
        }
        for root in &self.onedrive
        {
            folders.push(root.join("Documents"));
        }
        return folders;
    }
}

/// The user's Documents folder as Windows reports it (`FOLDERID_Documents`).
#[cfg(windows)]
fn known_documents_folder() -> Option<PathBuf>
{
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct KnownFolderId
    {
        data1: u32,
        data2: u16,
        data3: u16,
        // literal: allow: the field is part of the Win32 structure's binary layout
        data4: [u8; 8],
    }

    #[link(name = "shell32")]
    unsafe extern "system"
    {
        fn SHGetKnownFolderPath(
            folder: *const KnownFolderId,
            flags: u32,
            token: *mut c_void,
            path: *mut *mut u16,
        ) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system"
    {
        fn CoTaskMemFree(memory: *mut c_void);
    }

    const FOLDERID_DOCUMENTS: KnownFolderId = KnownFolderId {
        data1: 0xFDD3_9AD0,
        data2: 0x238F,
        data3: 0x46AF,
        data4: [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7],
    };
    let mut raw: *mut u16 = std::ptr::null_mut();
    // SAFETY: the folder id is a valid KNOWNFOLDERID, a null token names the current user, and `raw` is a live out pointer the call fills with a CoTaskMem string.
    let result = unsafe { SHGetKnownFolderPath(&FOLDERID_DOCUMENTS, 0, std::ptr::null_mut(), &mut raw) };
    let path = if result == 0 && !raw.is_null()
    {
        // SAFETY: on success `raw` points at a NUL-terminated UTF-16 string the call allocated; it is read up to its terminator before being freed below.
        let length = (0..).take_while(|&index| unsafe { *raw.add(index) } != 0).count();
        // SAFETY: `length` units before the terminator were just read through the same valid pointer.
        let units = unsafe { std::slice::from_raw_parts(raw, length) };
        Some(PathBuf::from(std::ffi::OsString::from_wide(units)))
    }
    else
    {
        None
    };
    // SAFETY: the string is freed exactly once with CoTaskMemFree, as SHGetKnownFolderPath requires whether it succeeded or not; a null pointer is accepted.
    unsafe
    {
        CoTaskMemFree(raw.cast());
    }
    return path.filter(|path| !path.as_os_str().is_empty());
}

#[cfg(not(windows))]
fn known_documents_folder() -> Option<PathBuf>
{
    return None;
}

fn save_root_candidates(adapter: Option<GameAdapterId>) -> Vec<PathBuf>
{
    return save_root_candidates_from(adapter, &DocumentHomes::current());
}

fn save_root_candidates_from(adapter: Option<GameAdapterId>, homes: &DocumentHomes) -> Vec<PathBuf>
{
    let locations = adapter
        .unwrap_or(GameAdapterId::GtaSa)
        .save_locations();
    let mut candidates = Vec::new();
    let documents = homes.documents();
    for folder in locations.documents_folders
    {
        for home in &documents
        {
            let mut path = home.clone();
            for segment in *folder
            {
                path = path.join(segment);
            }
            candidates.push(path);
        }
    }
    if let Some(folder) = locations.local_app_data_folder
        && let Some(local) = env::var_os("LOCALAPPDATA")
    {
        // Preferred over the Documents fallback.
        let mut path = PathBuf::from(local);
        for segment in folder
        {
            path = path.join(segment);
        }
        candidates.insert(0, path);
    }
    if let Some(app_id) = locations.steam_app_id
    {
        let mut steam = steam_userdata_remote_candidates(app_id);
        steam.append(&mut candidates);
        candidates = steam;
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
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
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
