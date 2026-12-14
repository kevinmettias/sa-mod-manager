use crate::prelude::*;
use sha2::{Digest, Sha256};

/// One file in a copy-on-write environment.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct CowEntry
{
    /// Path relative to the environment root, using forward slashes.
    pub(crate) path: String,
    /// `link` for a hardlink to the base install, `copy` for a real copy.
    pub(crate) kind: String,
    pub(crate) bytes: u64,
    pub(crate) modified_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) nlink: Option<u64>,
    /// Present for overlay files, absent for base files (sized/dated instead).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mod_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CowStats
{
    /// How the base game's files entered the environment.
    #[serde(flatten)]
    pub(crate) base: BaseFileStatCounts,
    pub(crate) cloned_bytes: u64,
    pub(crate) overlay_files: usize,
    pub(crate) copied_bytes: u64,
}

/// Base-file totals by the way each file entered an environment: linked,
/// block-cloned (independent extents, shared blocks until written), or copied.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BaseFileStatCounts
{
    #[serde(rename = "base_files")]
    pub(crate) files: usize,
    #[serde(rename = "linked_base_files")]
    pub(crate) linked: usize,
    #[serde(rename = "cloned_base_files")]
    pub(crate) cloned: usize,
    #[serde(rename = "copied_base_files")]
    pub(crate) copied: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct CowManifest
{
    pub(crate) version: u32,
    pub(crate) profile: String,
    pub(crate) install_root: String,
    pub(crate) environment_root: String,
    pub(crate) created_unix: u64,
    /// `profile_manifest_hash` at build time; absent in older manifests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) profile_hash: Option<String>,
    /// `profile_inputs_revision` at build time: every profile, mod config and
    /// ModLoader priority edit a run honours changes it. Absent in older
    /// manifests, which are judged by `profile_hash` alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) inputs_revision: Option<String>,
    /// The installed game version record the environment was built against.
    /// A later change marks the environment stale; absent in older manifests
    /// and when no version has been recorded yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
    /// The recorded game's update generation at build time. The manager bumps
    /// it on every change it counts as a game update, including an exe or a
    /// Steam revalidation the version label above does not show. Absent in
    /// older manifests, which are judged by the label alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) game_generation: Option<u64>,
    /// True when the environment was built entirely from copies. Hardlinked
    /// base files share storage with the install, so an in-place write through
    /// the environment can reach the base; older manifests compute this from
    /// `stats.linked_base_files`.
    #[serde(default)]
    pub(crate) write_isolated: bool,
    /// Stable digest of the environment's inputs (profile configuration, base
    /// file identities, overlay contents). Independent of build mode,
    /// timestamps and machine paths, so two builds from the same game version
    /// and mod set can be compared. Absent in older manifests.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) recipe_sha256: String,
    pub(crate) base: Vec<CowEntry>,
    pub(crate) overlay: Vec<CowEntry>,
    pub(crate) stats: CowStats,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CowBuildReport
{
    pub(crate) profile: String,
    pub(crate) environment_root: String,
    pub(crate) manifest_path: String,
    pub(crate) recipe_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
    pub(crate) stats: CowStats,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CowVerifyReport
{
    pub(crate) profile: String,
    pub(crate) environment_root: String,
    pub(crate) ok: bool,
    /// The manifest's recipe digest, so a caller can compare this environment
    /// with another build or a recorded expectation.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) recipe_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
    pub(crate) missing: Vec<String>,
    pub(crate) changed: Vec<String>,
    /// Files present under the environment root that the manifest does not
    /// know about (for example an injected DLL). Reported, not a failure: games
    /// legitimately create files in their environment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) unexpected: Vec<String>,
    /// Unexpected executable/runtime content (DLL/ASI/EXE/script). These block
    /// verification; logs and caches do not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) unsafe_unexpected: Vec<String>,
    pub(crate) notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CowLaunchReport
{
    pub(crate) profile: String,
    pub(crate) environment_root: String,
    pub(crate) pid: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) exit_code: Option<i32>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CowStatus
{
    pub(crate) profile: String,
    pub(crate) built: bool,
    /// The profile or installed game version changed since the environment was
    /// built.
    pub(crate) stale: bool,
    /// The installed game version record changed since the build (both values
    /// present and different).
    #[serde(default)]
    pub(crate) game_version_changed: bool,
    pub(crate) environment_root: String,
    /// False when any base file is hardlinked: the environment is not a
    /// guaranteed write barrier for the install.
    #[serde(default)]
    pub(crate) write_isolated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) manifest: Option<CowManifest>,
}

fn deployment_directory(game_root: &Path, profile: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("deployments")
        .join(safe_name(profile));
}

pub(crate) fn environment_root(game_root: &Path, profile: &str) -> PathBuf
{
    return deployment_directory(game_root, profile).join("root");
}

fn manifest_path(game_root: &Path, profile: &str) -> PathBuf
{
    return deployment_directory(game_root, profile).join("environment.json");
}

/// Whether the profile's deployment folder holds a built environment. Its
/// root appears only when a build renames staging into place, after writing
/// the manifest, so a manifest without a root is a build that never finished.
/// A failed build leaves the folder behind without one; trashing that debris
/// as an "environment" batch made pruning (which keeps the newest batches)
/// delete the real previous environment instead.
fn has_environment_hold(game_root: &Path, profile: &str) -> bool
{
    return environment_root(game_root, profile).exists();
}

fn relative_string(relative: &Path) -> String
{
    return relative
        .to_string_lossy()
        .replace('\\', "/");
}

fn modified_unix(metadata: &fs::Metadata) -> u64
{
    return metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

/// Launch-time entry check: size and mtime are the cheap path; when the mtime
/// moved but a recorded hash still matches, the file is unchanged.
///
/// The manager rewrites some environment files itself (for example when it
/// re-activates ModLoader), which updates mtimes without changing bytes. A full
/// hash pass on every launch is too slow for a multi-gigabyte environment, so a
/// metadata mismatch falls back to the recorded hash instead of refusing the
/// launch. An entry without a hash (a hardlink to the base install) stays
/// strict, because hashing the base on every launch is the cost this path
/// exists to avoid.
fn is_fast_entry_match(path: &Path, entry: &CowEntry, metadata: &fs::Metadata) -> bool
{
    if metadata.len() != entry.bytes
    {
        return false;
    }
    if modified_unix(metadata) == entry.modified_unix
    {
        return true;
    }
    let Some(expected) = entry.sha256.as_deref() else {
        return false;
    };
    return match sha256_file(path)
    {
        Ok(actual) => actual == expected,
        Err(_) => false,
    };
}

#[cfg(windows)]
// the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
#[repr(C)]
struct ByHandleFileInformation
{
    file_attributes: u32,
    creation_time_low: u32,
    creation_time_high: u32,
    last_access_time_low: u32,
    last_access_time_high: u32,
    last_write_time_low: u32,
    last_write_time_high: u32,
    volume_serial_number: u32,
    file_size_high: u32,
    file_size_low: u32,
    number_of_links: u32,
    file_index_high: u32,
    file_index_low: u32,
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system"
{
    fn GetFileInformationByHandle(
        file: *mut std::ffi::c_void,
        information: *mut ByHandleFileInformation,
    ) -> i32;
}

/// Link count via `GetFileInformationByHandle`; the stable Rust metadata API
/// does not expose it. `None` when the handle cannot be opened.
#[cfg(windows)]
pub(crate) fn link_count(path: &Path) -> Option<u64>
{
    use std::os::windows::io::AsRawHandle;
    // SAFETY: ByHandleFileInformation is a plain Win32 struct of integers; an all-zero value is valid, and the kernel fills it before it is read.
    let mut information: ByHandleFileInformation = unsafe { std::mem::zeroed() };
    // SAFETY: file.as_raw_handle() is a valid open handle owned by `file` for the whole call; `information` is a live, correctly sized, exclusively borrowed out-parameter.
    let ok = unsafe {
        let file = fs::File::open(path).ok()?;
        GetFileInformationByHandle(file.as_raw_handle(), &mut information)
    };
    if ok == 0
    {
        return None;
    }
    return Some(information.number_of_links as u64);
}

#[cfg(not(windows))]
pub(crate) fn link_count(_path: &Path) -> Option<u64>
{
    return None;
}

const FSCTL_DUPLICATE_EXTENTS_TO_FILE: u32 = 0x0009_8344;
/// Clone a file with an NTFS block clone (FSCTL_DUPLICATE_EXTENTS_TO_FILE):
/// the destination gets its own extents, so later writes are independent, while
/// the data blocks are shared until modified. Best-effort: false means the
/// caller copies instead.
#[cfg(windows)]
fn is_cloneable_file_block(source: &Path, destination: &Path) -> bool
{
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    // the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
    #[repr(C)]
    struct DuplicateExtentsData
    {
        file_handle: *mut c_void,
        source_offset: i64,
        target_offset: i64,
        byte_count: i64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn DeviceIoControl(
            device: *mut c_void,
            control: u32,
            input: *mut c_void,
            input_bytes: u32,
            output: *mut c_void,
            output_bytes: u32,
            returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
    }

    // CTL_CODE(FILE_DEVICE_FILE_SYSTEM, 209, METHOD_BUFFERED, FILE_WRITE_DATA)
    let Ok(source_file) = fs::File::open(source) else {
        return false;
    };
    let Ok(destination_file) = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
    else {
        return false;
    };
    let Ok(bytes) = source_file.metadata().map(|metadata| metadata.len()) else {
        let _ = fs::remove_file(destination);
        return false;
    };
    if bytes == 0
    {
        return source_file.metadata().is_ok();
    }
    if destination_file.set_len(bytes).is_err()
    {
        let _ = fs::remove_file(destination);
        return false;
    }
    // SAFETY: both raw handles belong to open files owned by locals; `data` is an initialised DuplicateExtentsData whose pointer and size match; a null output buffer with zero size is allowed, and `returned` is a live u32.
    let ok = unsafe {
        let mut data = DuplicateExtentsData {
            file_handle: source_file.as_raw_handle(),
            source_offset: 0,
            target_offset: 0,
            byte_count: bytes as i64,
        };
        let mut returned = 0u32;
        DeviceIoControl(
            destination_file.as_raw_handle(),
            FSCTL_DUPLICATE_EXTENTS_TO_FILE,
            &mut data as *mut DuplicateExtentsData as *mut c_void,
            std::mem::size_of::<DuplicateExtentsData>() as u32,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    drop(destination_file);
    if ok == 0
    {
        let _ = fs::remove_file(destination);
        return false;
    }
    return true;
}

#[cfg(not(windows))]
fn is_cloneable_file_block(_source: &Path, _destination: &Path) -> bool
{
    return false;
}

const RESERVE: u64 = 256 * 1024 * 1024;
/// Bytes still needed before an isolated build is allowed to start. A copy
/// needs the base install's size; a supported block clone needs almost nothing,
/// but a small reserve keeps room for the staging manifest and logs. A
/// `None` means the volume cannot be inspected (the build proceeds and the OS
/// reports a real failure).
fn disk_space_shortfall(required: u64, available: u64) -> Option<(u64, u64)>
{
    let needed = required.saturating_add(RESERVE);
    return (available < needed).then_some((needed, available));
}

#[cfg(windows)]
fn free_space_bytes(path: &Path) -> Option<u64>
{
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            available: *mut u64,
            total: *mut u64,
            total_free: *mut u64,
        ) -> i32;
    }

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let mut available = 0u64;
    // SAFETY: the path is NUL-terminated and the three output pointers reference
    // live u64 values for the duration of the call.
    let ok = unsafe {
        let mut total = 0u64;
        let mut total_free = 0u64;
        GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut total_free)
    };
    if ok == 0
    {
        return None;
    }
    return Some(available);
}

#[cfg(not(windows))]
fn free_space_bytes(_path: &Path) -> Option<u64>
{
    return None;
}

/// Payload used to probe whether the volume supports a block clone.
const CLONE_PROBE_BYTES: usize = 64 * 1024;
/// Only assets at least this large are hardlinked into an environment.
const HARDLINK_MIN_BYTES: u64 = 1_048_576;
/// Progress is reported once per this many completed files.
const PROGRESS_ENTRY_BATCH: usize = 16;
/// `sha256:` plus a 64-character hex digest.
const SHA256_LABELED_HEX_BYTES: usize = 71;
/// How many unexpected entries a verification report names.
const UNEXPECTED_ENTRY_LIMIT: usize = 200;
/// How many example paths an error message lists.
const ERROR_SAMPLE_LIMIT: usize = 8;
/// Whether this volume supports a block clone, probed with two small files in
/// the build destination. False means large assets will be copied, so the
/// disk-space preflight must reserve their full size.
fn is_clone_supported(directory: &Path) -> bool
{
    let source = directory.join(".clone-probe-source");
    let destination = directory.join(".clone-probe-destination");
    let payload = vec![0u8; CLONE_PROBE_BYTES];
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if fs::write(&source, &payload).is_err() || fs::write(&destination, &payload).is_err()
    {
        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&destination);
        return false;
    }
    let supported = is_cloneable_file_block(&source, &destination);
    let _ = fs::remove_file(&source);
    let _ = fs::remove_file(&destination);
    return supported;
}

fn place_base_file(
    source: &Path,
    destination: &Path,
    relative: &Path,
    options: PlacementOptions,
) -> Result<(&'static str, u64, Option<String>), AppError>
{
    let PlacementOptions {
        hardlink,
        hash_links,
        clone,
    } = options;
    if let Some(parent) = destination.parent()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("create directory {}", parent.display()))?;
    }
    let metadata = fs::metadata(source)
        .with_context(|| format!("read metadata {}", source.display()))?;
    let bytes = metadata.len();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if clone && should_link(relative, bytes) && is_cloneable_file_block(source, destination)
    {
        // Cloned extents are independent of the base file; a write through the
        // environment cannot reach the install.
        return Ok(("clone", bytes, None));
    }
    if hardlink && should_link(relative, bytes)
    {
        match fs::hard_link(source, destination)
        {
            Ok(()) =>
            {
                // Opt-in: hash the shared file so a later in-place write is
                // detectable even though size/mtime/link count can be spoofed.
                let sha256 = hash_links.then(|| sha256_file(source).ok()).flatten();
                return Ok(("link", bytes, sha256));
            }
            Err(err) => {
                log_debug!(
                    "hardlink failed for {} ({err}); copying instead",
                    source.display()
                );
            }
        }
    }
    copy_file_atomic(source, destination)?;
    // Copies are ours; record strong identity so verification can detect an
    // in-place change independent of size/mtime.
    let sha256 = sha256_file(destination).ok();
    return Ok(("copy", bytes, sha256));
}

/// Whether a base file may be hardlinked, hash-checked, or block-cloned.
struct PlacementOptions
{
    hardlink: bool,
    hash_links: bool,
    clone: bool,
}

/// Only large, immutable game assets are hardlinked. Anything the game or the
/// manager may rewrite (executables, loaders, configs, data tables, logs) is a
/// real copy, so an in-place write cannot reach the base install.
fn should_link(relative: &Path, bytes: u64) -> bool
{
    let extension = relative
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // Anything the game or a tool commonly rewrites stays a copy, even when
    // large (data tables, configs, executables, loaders, scripts).
    if matches!(
        extension.as_str(),
        "ini" | "cfg" | "dat" | "log" | "txt" | "json" | "xml" | "set" | "exe" | "dll" | "asi"
            | "cs" | "lua" | "b" | "md"
    )
    {
        return false;
    }
    if bytes >= HARDLINK_MIN_BYTES
    {
        return true;
    }
    return matches!(
        extension.as_str(),
        "img" | "txd" | "dff" | "ipl" | "ide" | "col" | "ifp" | "gxt" | "wav" | "mp3" | "ogg"
            | "rpf" | "vpp_pc" | "bnk" | "awc" | "wad" | "bsa"
    );
}

/// Base ModLoader folders not requested by the profile are left out of the
/// environment; the profile's overlay supplies its own folders. `.data`,
/// `.profiles` and files directly under `modloader` (the ini) are kept. Names
/// compare as the file system does, so a `ModLoader` folder is the same one.
fn is_skipping_base_modloader(relative: &Path) -> bool
{
    let mut parts = relative.components();
    let Some(first) = parts.next() else {
        return false;
    };
    if !first.as_os_str().to_string_lossy().eq_ignore_ascii_case("modloader")
    {
        return false;
    }
    let Some(second) = parts.next() else {
        return false;
    };
    let name = second.as_os_str().to_string_lossy();
    if name.eq_ignore_ascii_case(".data") || name.eq_ignore_ascii_case(".profiles")
    {
        return false;
    }
    return parts.next().is_some();
}

/// A game-relative path compared the way the file system does: separators
/// unified and case folded.
fn base_relative_key(relative: &Path) -> String
{
    return entry_key(&relative.to_string_lossy());
}

fn apply_environment_patches(
    build: &EnvironmentBuild<'_>,
    manifest: &mut CowManifest,
    overlay_paths: &mut std::collections::BTreeSet<String>,
) -> Result<(), AppError>
{
    let EnvironmentBuild {
        root,
        game_root,
        profile_name,
    } = *build;
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path)?;
    for (target, operations) in crate::planning::parse_profile_patches(&profile.extra)?
    {
        let relative = path_from_package_root(&target)?;
        let dest = root.join(&relative);
        if !dest.is_file()
        {
            log_warn!("patch target missing in the environment, skipped: {target}");
            continue;
        }
        let rendered = crate::planning::render_profile_patch(&dest, &target, &operations)?;
        for unmatched in &rendered.unmatched
        {
            log_warn!("patch matched nothing in {target}: {unmatched}");
        }
        let Some(content) = rendered.content else {
            continue;
        };
        write_bytes_atomic(&dest, &content)?;
        let metadata = fs::metadata(&dest).with_context(|| format!("read metadata {}", dest.display()))?;
        let path = relative_string(&relative);
        let key = entry_key(&path);
        // The last overlay written to this path is the file the patch edited.
        let mod_id = manifest
            .overlay
            .iter()
            .rev()
            .find(|entry| entry_key(&entry.path) == key)
            .and_then(|entry| entry.mod_id.clone());
        manifest.overlay.retain(|entry| entry_key(&entry.path) != key);
        manifest.overlay.push(CowEntry {
            path,
            kind: "overlay".to_string(),
            bytes: metadata.len(),
            modified_unix: modified_unix(&metadata),
            nlink: None,
            sha256: Some(sha256_file(&dest)?),
            mod_id,
        });
        overlay_paths.insert(key);
        log_info!("patched {target} in the environment: {} line edit(s)", rendered.applied);
    }
    return Ok(());
}

/// The re-rendered `modloader.ini`, and why the environment still needs a
/// rebuild when a refresh cannot make it current.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct EnvironmentRefresh
{
    #[serde(flatten)]
    pub(crate) entry: CowEntry,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) rebuild_reason: Option<String>,
}

/// Re-render the environment's ModLoader profile and record the new
/// `modloader.ini` identity in the manifest.
///
/// A profile's disabled/priority set can change without any game content
/// changing, and rebuilding a multi-gigabyte environment to rewrite one ini is
/// wasteful. The environment must already exist; only the manager-owned runtime
/// file and its manifest entry are replaced. A disabled `ModLoader` mod's folder
/// stays in the environment and is switched off with `IgnoreMods`. When the
/// environment then holds what a build would make of the profile, the profile
/// is recorded as current; otherwise it stays stale, with the reason.
pub(crate) fn refresh_environment_modloader(
    game_root: &Path,
    profile_name: &str,
) -> Result<EnvironmentRefresh, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    let root = environment_root(game_root, profile_name);
    if !root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` is not built"
        )));
    }
    let manifest = read_manifest(game_root, profile_name)?.ok_or_else(|| {
        AppError::Usage(format!("environment manifest is missing for `{profile_name}`"))
    })?;
    let currency = refresh_currency(game_root, profile_name, &manifest)?;
    let environment = EnvironmentBuild {
        root: &root,
        game_root,
        profile_name,
    };
    let entry = activate_environment_modloader(&environment, &currency.ignore_folders)?.ok_or_else(
        || AppError::Tool("could not render the ModLoader profile".to_string()),
    )?;
    record_overlay_entry(game_root, profile_name, &entry)?;
    if currency.rebuild_reason.is_none()
    {
        record_current_profile(game_root, profile_name)?;
    }
    return Ok(EnvironmentRefresh {
        entry,
        rebuild_reason: currency.rebuild_reason,
    });
}

/// Render the profile as a native ModLoader profile inside the environment and
/// activate it, so per-folder priorities and load order apply exactly as in a
/// base-install run. Falls back to `Default` if the profile is unreadable.
/// `ignore_folders` are mod folders the environment holds that the profile no
/// longer places: ignored whatever priority the profile pins for them.
fn activate_environment_modloader(
    environment: &EnvironmentBuild<'_>,
    ignore_folders: &[String],
) -> Result<Option<CowEntry>, AppError>
{
    let EnvironmentBuild {
        root,
        game_root,
        profile_name,
    } = *environment;
    let ini = root.join("modloader").join("modloader.ini");
    // A clean base has no ModLoader directory at all. The profile overlay can
    // bring the loader and its folders, so render the profile into a fresh ini
    // instead of silently leaving ModLoader on its Default profile (which would
    // ignore the manager's per-folder disable/priority decisions).
    // ModLoader writes the ini in the system code page; it is read in its
    // own encoding and written back in it, so folder names keep their bytes.
    let (text, encoding) = if ini.is_file()
    {
        read_text_any_encoding_capped(&ini, MAX_CONTROL_FILE_BYTES)?
    }
    else
    {
        (String::new(), TextEncoding::Utf8)
    };
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let mut folder_overrides = super::modloader_priority::read_modloader_overrides(
        &state_directory(game_root),
        profile_name,
    );
    // An override of zero or less is ModLoader's IgnoreMods.
    for folder in ignore_folders
    {
        folder_overrides.insert(folder.clone(), 0);
    }
    let rendered = match read_profile_json(&profile_path)
    {
        Ok(profile) => {
            let ignore_files: Vec<String> = profile
                .extra
                .get("ignore_files")
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            render_profile_modloader_ini(
        &text,
        profile_name,
        crate::planning::ModloaderRender {
            entries: &profile.mods,
            folder_overrides: &folder_overrides,
            ignore_files: &ignore_files,
            modloader_root: &root.join("modloader"),
        },
    )?
        }
        Err(_) => None,
    };
    let result = match rendered
    {
        Some(rendered) => rendered,
        None => force_default_profile(&text),
    };
    if let Some(parent) = ini.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let bytes = super::modloader_priority::encode_ini_as_read(&result, &text, encoding)?;
    write_bytes_atomic(&ini, &bytes)?;
    let metadata = fs::metadata(&ini)
        .with_context(|| format!("read metadata {}", ini.display()))?;
    return Ok(Some(CowEntry {
        path: "modloader/modloader.ini".to_string(),
        kind: "overlay".to_string(),
        bytes: metadata.len(),
        modified_unix: modified_unix(&metadata),
        nlink: None,
        sha256: Some(sha256_file(&ini)?),
        mod_id: None,
    }));
}

fn force_default_profile(text: &str) -> String
{
    let mut lines: Vec<String> = Vec::new();
    let mut replaced = false;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if !replaced
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && trimmed
                .split('=')
                .next()
                .map(|key| key.trim().eq_ignore_ascii_case("profile"))
                .unwrap_or(false)
        {
            lines.push("Profile = Default".to_string());
            replaced = true;
            continue;
        }
        lines.push(line.to_string());
    }
    let mut result = lines.join("\n");
    if !replaced
    {
        result.push_str("\n\n[Folder.Config]\nProfile = Default");
    }
    result.push('\n');
    return result;
}

/// Write or replace one manager-owned file in an existing environment and
/// record its identity in the manifest, so verification accepts it and a later
/// launch checks its hash. Used for compatibility wrappers the manager owns.
pub(crate) struct EnvironmentOverlay<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile_name: &'a str,
    pub(crate) relative_path: &'a str,
    pub(crate) bytes: &'a [u8],
    pub(crate) mod_id: &'a str,
}

pub(crate) fn write_environment_overlay(
    overlay: EnvironmentOverlay<'_>,
) -> Result<CowEntry, AppError>
{
    let relative = path_from_package_root(overlay.relative_path)?;
    if relative.as_os_str().is_empty()
    {
        return Err(usage_error("an overlay file needs a path"));
    }
    let _lock = acquire_run_lock(overlay.game_root)?;
    let root = environment_root(overlay.game_root, overlay.profile_name);
    if !root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "environment for `{}` is not built",
            overlay.profile_name
        )));
    }
    let destination = root.join(&relative);
    if let Some(parent) = destination.parent()
    {
        fs::create_dir_all(parent)?;
    }
    write_bytes_atomic(&destination, overlay.bytes)?;
    let entry = CowEntry {
        path: relative_string(&relative),
        kind: "overlay".to_string(),
        bytes: overlay.bytes.len() as u64,
        modified_unix: unix_now(),
        nlink: None,
        sha256: Some(sha256_file(&destination)?),
        mod_id: Some(overlay.mod_id.to_string()),
    };
    if let Err(err) = record_overlay_entry(overlay.game_root, overlay.profile_name, &entry)
    {
        let _ = fs::remove_file(&destination);
        return Err(err);
    }
    return Ok(entry);
}
/// Remove one manager-owned overlay file and its manifest entry. Returns false
/// when the environment has no such entry, so a repeated remove is harmless.
pub(crate) fn remove_environment_overlay(
    game_root: &Path,
    profile_name: &str,
    relative_path: &str,
    mod_id: &str,
) -> Result<bool, AppError>
{
    let relative = path_from_package_root(relative_path)?;
    let key = entry_key(&relative_string(&relative));
    let _lock = acquire_run_lock(game_root)?;
    let Some(mut manifest) = read_manifest(game_root, profile_name)? else {
        return Ok(false);
    };
    let owns_entry = manifest.overlay.iter().any(|entry| {
        entry_key(&entry.path) == key && entry.mod_id.as_deref() == Some(mod_id)
    });
    if !owns_entry
    {
        return Ok(false);
    }
    let root = environment_root(game_root, profile_name);
    let destination = root.join(&relative);
    if destination.is_file()
    {
        fs::remove_file(&destination)
            .with_context(|| format!("remove {}", destination.display()))?;
    }
    manifest
        .overlay
        .retain(|entry| entry_key(&entry.path) != key);
    finalize_stats(&mut manifest);
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    write_manifest_file(game_root, profile_name, &manifest)?;
    return Ok(true);
}

/// The manifest entry for one environment path, for status reporting.
pub(crate) fn environment_overlay_entry(
    game_root: &Path,
    profile_name: &str,
    relative_path: &str,
) -> Option<CowEntry>
{
    let relative = path_from_package_root(relative_path).ok()?;
    let key = entry_key(&relative_string(&relative));
    let manifest = read_manifest(game_root, profile_name).ok()??;
    return manifest
        .overlay
        .into_iter()
        .find(|entry| entry_key(&entry.path) == key);
}

/// Apply the profile's line patches inside the environment, as a run applies
/// them to the game. A patched file is written through a staging file, never
/// in place through a link into the install, and becomes an overlay entry the
/// launch check verifies.
/// The environment being built: its staging root and the profile it mirrors.
struct EnvironmentBuild<'a>
{
    root: &'a Path,
    game_root: &'a Path,
    profile_name: &'a str,
}

fn base_entry(
    relative: &Path,
    facts: BaseEntryFacts<'_>,
) -> CowEntry
{
    let BaseEntryFacts {
        kind,
        bytes,
        metadata,
        nlink,
    } = facts;
    return CowEntry {
        path: relative_string(relative),
        kind: kind.to_string(),
        bytes,
        modified_unix: modified_unix(metadata),
        nlink,
        sha256: None,
        mod_id: None,
    };
}

/// Build an environment that is a true write barrier: no base file is
/// hardlinked. Large assets are block-cloned where supported and copied where
/// not.
pub(crate) fn build_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowBuildReport, AppError>
{
    return build_environment_with_options(
        game_root,
        profile_name,
        CowBuildOptions::default(),
    );
}

fn record_overlay_entry(
    game_root: &Path,
    profile_name: &str,
    entry: &CowEntry,
) -> Result<(), AppError>
{
    let mut manifest = read_manifest(game_root, profile_name)?.ok_or_else(|| {
        AppError::Usage(format!(
            "environment manifest is missing for `{profile_name}`"
        ))
    })?;
    manifest
        .overlay
        .retain(|existing| entry_key(&existing.path) != entry_key(&entry.path));
    manifest.overlay.push(entry.clone());
    finalize_stats(&mut manifest);
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    write_manifest_file(game_root, profile_name, &manifest)?;
    return Ok(());
}

/// Record the profile as the one the environment now expresses, after a
/// refresh found nothing a rebuild would change.
fn record_current_profile(game_root: &Path, profile_name: &str) -> Result<(), AppError>
{
    let mut manifest = read_manifest(game_root, profile_name)?.ok_or_else(|| {
        AppError::Usage(format!(
            "environment manifest is missing for `{profile_name}`"
        ))
    })?;
    manifest.profile_hash = profile_manifest_hash(game_root, profile_name).ok();
    manifest.inputs_revision = super::profile_inputs_revision(game_root, profile_name).ok();
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    write_manifest_file(game_root, profile_name, &manifest)?;
    return Ok(());
}

/// Facts about one placed base file.
struct BaseEntryFacts<'a>
{
    kind: &'a str,
    bytes: u64,
    metadata: &'a fs::Metadata,
    nlink: Option<u64>,
}

fn write_manifest_file(
    game_root: &Path,
    profile_name: &str,
    manifest: &CowManifest,
) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(manifest)
        .map_err(|err| AppError::Tool(format!("serialize environment manifest: {err}")))?;
    let manifest_path_value = manifest_path(game_root, profile_name);
    write_text_atomic(&manifest_path_value, &format!("{text}\n"))?;
    return Ok(());
}

/// Build a copy-on-write environment for one profile: a separate game root made
/// from hardlinked/copied base files plus the profile's placement plan. The base
/// install is never written to. The build is staged and renamed into place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CowBuildOptions
{
    /// Opt-in space saving: hardlink large base assets instead of isolating
    /// them. A hardlink shares its inode with the install, so it is not a write
    /// barrier and is never the default for an environment build.
    pub(crate) hardlink: bool,
    /// Hash hardlinked base files at build time so verification can detect an
    /// in-place write through the environment (costs a full read of them).
    pub(crate) hash_links: bool,
    /// Isolate large base assets with an NTFS block clone (separate extents,
    /// near-zero initial space) instead of a hardlink; falls back to a full
    /// copy where cloning is unsupported. Implies no hardlinks.
    pub(crate) clone: bool,
    /// Whether the profile's preflight blockers are overridden, as
    /// `prepare-run --force` overrides them for a native run.
    pub(crate) force: ForceMode,
}

impl Default for CowBuildOptions
{
    fn default() -> Self
    {
        return Self {
            // Isolated by default: block-clone large assets where the volume
            // supports it and copy the rest. Hardlinking is opt-in.
            hardlink: false,
            hash_links: false,
            clone: true,
            force: ForceMode::Unforced,
        };
    }
}

/// The identity of a manifest path. The environment lives on a
/// case-insensitive file system, so `data/Mod.dat` and `data/mod.dat` are one
/// file: whichever entry wrote it last owns it.
fn entry_key(path: &str) -> String
{
    return path.replace('\\', "/").to_lowercase();
}

/// Build progress for a long copy/clone. The UI shows this while a large
/// environment is created in the background.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct CowBuildProgress
{
    /// `base`, `overlay` or `finalizing`.
    pub(crate) phase: String,
    pub(crate) files_done: usize,
    pub(crate) files_total: usize,
}

pub(crate) fn build_environment_with_options(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
) -> Result<CowBuildReport, AppError>
{
    return build_environment_with_options_and_progress(
        game_root,
        profile_name,
        options,
        None,
    );
}

pub(crate) fn build_environment_with_options_and_progress(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
) -> Result<CowBuildReport, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    ensure_environment_preflight(game_root, profile_name, options.force)?;
    return build_environment_with_options_and_progress_locked(
        game_root,
        profile_name,
        options,
        progress,
    );
}

/// Refuse to build an environment from a profile a native run refuses. The
/// environment copies the same content, so a mod awaiting review, a library
/// that lost files or an unmet requirement is as wrong here. The preflight
/// logs its warnings, and forced, each blocker as the override it is.
fn ensure_environment_preflight(game_root: &Path, profile_name: &str, force: ForceMode) -> Result<(), AppError>
{
    let preflight = super::preflight_profile(game_root, profile_name, force)?;
    if preflight.is_blocked()
    {
        return Err(AppError::Usage(preflight.blocker_message()));
    }
    return Ok(());
}

fn build_environment_with_options_and_progress_locked(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
) -> Result<CowBuildReport, AppError>
{
    // The game folder is copied as the environment's vanilla base; a run's
    // files still in it would become part of every launch from it.
    super::baseline::ensure_no_mods_in_place(game_root, "building an environment")?;
    // Cloning isolates large assets without copying them; it rules out
    // hardlinks for those files.
    let clone = options.clone;
    let hardlink = options.hardlink && !clone;
    let hash_links = options.hash_links;
    ensure_state(game_root)?;
    let root = environment_root(game_root, profile_name);
    let manifest_path = manifest_path(game_root, profile_name);
    // A build writes the manifest, then renames the staging directory into
    // place. An interruption between those steps leaves a manifest for a root
    // that never appeared; that build never completed, so discard the record
    // and build again instead of refusing forever.
    if manifest_path.exists() && !root.exists()
    {
        log_warn!(
            "discarding interrupted environment manifest for `{profile_name}` (no environment root)"
        );
        fs::remove_file(&manifest_path)?;
    }
    if root.exists() || manifest_path.exists()
    {
        return Err(AppError::Usage(format!(
            "environment for `{}` already exists at {}; remove the deployment directory to rebuild",
            profile_name,
            root.display()
        )));
    }
    let deployments = deployment_directory(game_root, profile_name);
    fs::create_dir_all(&deployments)?;
    // Staging folders for this profile that are old enough cannot belong to a
    // live build (a build that takes an hour has bigger problems); remove them
    // so interrupted builds do not accumulate. A concurrent fresh build keeps
    // its folder.
    remove_interrupted_staging(&deployments, profile_name);
    let staging = deployments.join(format!(
        ".building-{}-{}-{}",
        safe_name(profile_name),
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&staging)?;
    // An error part-way through a copy must not leave a large partial tree.
    // The rename below disarms the guard once the environment is in place.
    let mut staging_cleanup = StagingCleanup {
        path: staging.clone(),
        armed: true,
    };
    let plan = collect_run_plan_including_runtime(game_root, profile_name)?;
    let state = state_directory(game_root);
    let mut manifest = CowManifest {
        version: 1,
        profile: profile_name.to_string(),
        install_root: game_root.display().to_string(),
        environment_root: root.display().to_string(),
        created_unix: unix_now(),
        profile_hash: profile_manifest_hash(game_root, profile_name).ok(),
        inputs_revision: super::profile_inputs_revision(game_root, profile_name).ok(),
        game_version: current_game_version(game_root),
        game_generation: current_game_generation(game_root),
        write_isolated: true,
        recipe_sha256: String::new(),
        base: Vec::new(),
        overlay: Vec::new(),
        stats: CowStats::default(),
    };
    // Adopted mods are deployed where they lie, so the plan places none of
    // their files; the base walk must keep them even under modloader/.
    let in_place: BTreeSet<String> = plan
        .in_place
        .iter()
        .filter_map(|destination| destination.strip_prefix(game_root).ok())
        .map(base_relative_key)
        .collect();
    // What the game reads: a folder moved elsewhere behind a junction is part
    // of the game. A link into the manager's own state is not followed.
    let mut base_files = collect_files_following_links(game_root, std::slice::from_ref(&state))?;
    base_files.retain(|source| {
        if source.starts_with(&state)
        {
            return false;
        }
        let Ok(relative) = source.strip_prefix(game_root) else {
            return false;
        };
        return !is_skipping_base_modloader(relative) || in_place.contains(&base_relative_key(relative));
    });
    if !hardlink
    {
        let clone_available = clone && is_clone_supported(&staging);
        let required = if clone_available
        {
            0
        }
        else
        {
            base_files
                .iter()
                .filter_map(|file| fs::metadata(file).ok())
                .map(|metadata| metadata.len())
                .sum()
        };
        if let Some(available) = free_space_bytes(&deployments)
            && let Some((needed, available)) = disk_space_shortfall(required, available)
        {
            // The staging guard removes the probe/staging files on return.
            return Err(AppError::Usage(format!(
                "not enough free space to build an isolated environment: about {} is needed, {} is \
                 free on the volume holding {}; free space or build with --hardlink (shared \
                 storage, not a write barrier)",
                human_bytes(needed),
                human_bytes(available),
                deployments.display()
            )));
        }
    }
    let total_files = base_files.len() + plan.placements.len() + 1;
    let mut done_files = 0usize;
    let report_progress = |phase: &str, done: usize| {
        if let Some(callback) = progress
        {
            callback(CowBuildProgress {
                phase: phase.to_string(),
                files_done: done,
                files_total: total_files,
            });
        }
    };
    report_progress("base", 0);
    for source in base_files
    {
        let Ok(relative) = source.strip_prefix(game_root) else {
            continue;
        };
        let destination = staging.join(relative);
        let (kind, bytes, sha256) = place_base_file(
            &source,
            &destination,
            relative,
            PlacementOptions {
                hardlink,
                hash_links,
                clone,
            },
        )?;
        // Record the environment file's own metadata: a copy gets a fresh
        // mtime, a link shares the base inode.
        let metadata = fs::metadata(&destination)
            .with_context(|| format!("read metadata {}", destination.display()))?;
        let nlink = if kind == "link"
        {
            link_count(&destination)
        }
        else
        {
            None
        };
        let mut entry = base_entry(
            relative,
            BaseEntryFacts {
                kind,
                bytes,
                metadata: &metadata,
                nlink,
            },
        );
        entry.sha256 = sha256;
        manifest.base.push(entry);
        manifest.stats.base.files += 1;
        if kind == "link"
        {
            manifest.stats.base.linked += 1;
        }
        else if kind == "clone"
        {
            manifest.stats.base.cloned += 1;
            manifest.stats.cloned_bytes += bytes;
        }
        else
        {
            manifest.stats.base.copied += 1;
            manifest.stats.copied_bytes += bytes;
        }
        done_files += 1;
        if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
        {
            report_progress("base", done_files);
        }
    }
    report_progress("base", done_files);
    // Any remaining hardlink means an in-place write through the environment
    // can reach the install; clones and copies are independent.
    manifest.write_isolated = manifest.stats.base.linked == 0;
    let mut overlay_paths: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    report_progress("overlay", done_files);
    for placement in &plan.placements
    {
        let Ok(relative) = placement.destination.strip_prefix(game_root) else {
            manifest.overlay.push(CowEntry {
                path: placement.destination.display().to_string(),
                kind: "skip".to_string(),
                bytes: 0,
                modified_unix: 0,
                nlink: None,
                sha256: None,
                mod_id: Some(placement.mod_id.clone()),
            });
            done_files += 1;
            if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
            {
                report_progress("overlay", done_files);
            }
            continue;
        };
        let destination = staging.join(relative);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("create directory {}", parent.display()))?;
        }
        if !placement.source.exists()
        {
            manifest.overlay.push(CowEntry {
                path: relative_string(relative),
                kind: "missing".to_string(),
                bytes: 0,
                modified_unix: 0,
                nlink: None,
                sha256: None,
                mod_id: Some(placement.mod_id.clone()),
            });
            done_files += 1;
            if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
            {
                report_progress("overlay", done_files);
            }
            continue;
        }
        copy_file_atomic(&placement.source, &destination)?;
        let metadata = fs::metadata(&destination)
            .with_context(|| format!("read metadata {}", destination.display()))?;
        let bytes = metadata.len();
        manifest.overlay.push(CowEntry {
            path: relative_string(relative),
            kind: "overlay".to_string(),
            bytes,
            modified_unix: modified_unix(&metadata),
            nlink: None,
            sha256: Some(sha256_file(&destination)?),
            mod_id: Some(placement.mod_id.clone()),
        });
        overlay_paths.insert(entry_key(&relative_string(relative)));
        done_files += 1;
        if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
        {
            report_progress("overlay", done_files);
        }
    }
    // A run patches after every mod copy and before ModLoader's priorities.
    let environment = EnvironmentBuild {
        root: &staging,
        game_root,
        profile_name,
    };
    apply_environment_patches(&environment, &mut manifest, &mut overlay_paths)?;
    // A build copies only the profile's own folders: none to switch off.
    if let Some(entry) = activate_environment_modloader(&environment, &[])?
    {
        overlay_paths.insert(entry_key(&entry.path));
        manifest.overlay.push(entry);
        done_files += 1;
    }
    report_progress("finalizing", done_files.max(total_files));
    // An overlay replaces its base file; the base entry would otherwise claim a
    // link that the copy intentionally broke. The overlay entry owns the path.
    manifest
        .base
        .retain(|entry| !overlay_paths.contains(&entry_key(&entry.path)));
    finalize_stats(&mut manifest);
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize environment manifest: {err}")))?;
    write_text_atomic(&manifest_path, &format!("{text}\n"))?;
    fs::rename(&staging, &root)
        .with_context(|| format!("move environment into {}", root.display()))?;
    staging_cleanup.armed = false;
    return Ok(CowBuildReport {
        profile: profile_name.to_string(),
        environment_root: root.display().to_string(),
        manifest_path: manifest_path.display().to_string(),
        recipe_sha256: manifest.recipe_sha256,
        game_version: manifest.game_version,
        stats: manifest.stats,
    });
}

/// A stable digest of what the environment is made of, not how it was built.
/// Sorted rows make it independent of directory iteration order; overlay
/// entries carry their content hash and mod id. Base entries use path and size
/// only: a copy records a hash and a link does not, and hashing a whole game
/// install at build time would cost more than the digest is worth. Build mode
/// (link/clone/copy) and timestamps are deliberately excluded.
fn recipe_digest(
    profile_hash: Option<&str>,
    game_version: Option<&str>,
    base: &[CowEntry],
    overlay: &[CowEntry],
) -> String
{
    let mut rows: Vec<String> = Vec::new();
    if let Some(hash) = profile_hash
    {
        rows.push(format!("profile\t{hash}"));
    }
    if let Some(version) = game_version
    {
        rows.push(format!("game\t{version}"));
    }
    for entry in base
    {
        rows.push(format!("base\t{}\t{}", entry.path, entry.bytes));
    }
    for entry in overlay
    {
        rows.push(format!(
            "overlay\t{}\t{}\t{}\t{}\t{}",
            entry.path,
            entry.kind,
            entry.bytes,
            entry.sha256.as_deref().unwrap_or("-"),
            entry.mod_id.as_deref().unwrap_or("-")
        ));
    }
    rows.sort();
    let mut hasher = Sha256::new();
    hasher.update(b"sa-mod-manager environment recipe v1\n");
    for row in &rows
    {
        hasher.update(row.as_bytes());
        hasher.update(b"\n");
    }
    let mut hex = String::with_capacity(SHA256_LABELED_HEX_BYTES);
    hex.push_str("sha256:");
    for byte in hasher.finalize()
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return hex;
}

/// Removes a failed build's staging tree unless the build completed and moved
/// it into place.
struct StagingCleanup
{
    path: PathBuf,
    armed: bool,
}

impl Drop for StagingCleanup
{
    fn drop(&mut self)
    {
        if self.armed
        {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

const STALE_BUILD_SECS: u64 = 3600;
/// Remove staging directories left by an interrupted build of this profile.
/// Only folders older than `STALE_BUILD_SECS` are removed so a concurrent
/// fresh build keeps its own staging directory.
fn remove_interrupted_staging(deployments: &Path, profile_name: &str)
{
    let prefix = format!(".building-{}-", safe_name(profile_name));
    let Ok(entries) = fs::read_dir(deployments)
    else
    {
        return;
    };
    for entry in entries.flatten()
    {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(&prefix)
        {
            continue;
        }
        let Ok(metadata) = entry.metadata()
        else
        {
            continue;
        };
        if unix_now().saturating_sub(modified_unix(&metadata)) < STALE_BUILD_SECS
        {
            continue;
        }
        if let Err(err) = fs::remove_dir_all(entry.path())
        {
            log_warn!(
                "could not remove interrupted environment staging {}: {err}",
                entry.path().display()
            );
        }
    }
}

fn finalize_stats(manifest: &mut CowManifest)
{
    let linked_base_files = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "link")
        .count();
    let cloned_base_files = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "clone")
        .count();
    let cloned_bytes: u64 = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "clone")
        .map(|entry| entry.bytes)
        .sum();
    let copied_base_files = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "copy")
        .count();
    let base_bytes: u64 = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "copy")
        .map(|entry| entry.bytes)
        .sum();
    let overlay_files = manifest
        .overlay
        .iter()
        .filter(|entry| entry.kind == "overlay")
        .count();
    let overlay_bytes: u64 = manifest
        .overlay
        .iter()
        .filter(|entry| entry.kind == "overlay")
        .map(|entry| entry.bytes)
        .sum();
    manifest.stats = CowStats {
        base: BaseFileStatCounts {
            files: manifest.base.len(),
            linked: linked_base_files,
            cloned: cloned_base_files,
            copied: copied_base_files,
        },
        cloned_bytes,
        overlay_files,
        copied_bytes: base_bytes + overlay_bytes,
    };
}

/// Rebuild an environment, keeping the previous one in the manager trash so it
/// remains restorable. Used after a mod rollback or a profile change.
pub(crate) fn rebuild_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowBuildReport, AppError>
{
    return rebuild_environment_with_options(
        game_root,
        profile_name,
        CowBuildOptions::default(),
    );
}

pub(crate) fn rebuild_environment_with_options(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
) -> Result<CowBuildReport, AppError>
{
    return rebuild_environment_with_options_and_progress(
        game_root,
        profile_name,
        options,
        None,
    );
}

pub(crate) fn rebuild_environment_with_options_and_progress(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
) -> Result<CowBuildReport, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    // Refused before the current environment goes to the trash, so it stays.
    super::baseline::ensure_no_mods_in_place(game_root, "rebuilding an environment")?;
    ensure_environment_preflight(game_root, profile_name, options.force)?;
    // The player's data the game wrote into the environment (CLEO's script
    // saves) is not the build's to discard: it moves into the new one.
    let carried = stash_environment_user_data(game_root, profile_name)?;
    // Only a built environment goes to trash; a failed build's leftover
    // folder is reused by the build below.
    if has_environment_hold(game_root, profile_name)
    {
        let deployments = deployment_directory(game_root, profile_name);
        super::trash::move_paths_to_trash(game_root, "cow", &[deployments])?;
    }
    let report = build_environment_with_options_and_progress_locked(
        game_root,
        profile_name,
        options,
        progress,
    )?;
    if let Err(err) = restore_environment_user_data(game_root, profile_name, &carried)
    {
        log_warn!(
            "the rebuilt environment of `{profile_name}` lacks some of the player's data the old one held ({err}); it is in the trash with the previous environment"
        );
    }
    // The new environment verified before `build_...` returned. Only now is it
    // safe to discard older environments beyond the configured keep count; a
    // failed build above left the previous environment in trash restorable.
    match super::trash::prune_trash_kind(
        game_root,
        "cow",
        crate::settings::environment_trash_keep(),
    )
    {
        Ok((removed, bytes)) if removed > 0 =>
        {
            log_info!(
                "pruned {removed} old environment batch(es) from trash, {} freed",
                human_bytes(bytes)
            );
        }
        Ok(_) => {}
        Err(err) => log_warn!("could not prune old environment trash: {err}"),
    }
    return Ok(report);
}

/// Remove an environment into the manager trash. Returns whether one existed.
pub(crate) fn delete_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<bool, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    let deployments = deployment_directory(game_root, profile_name);
    // A folder without a built environment is a failed build's debris, not an
    // environment batch to keep; trashing it would evict a real one.
    if !has_environment_hold(game_root, profile_name)
    {
        return Ok(false);
    }
    super::trash::move_paths_to_trash(game_root, "cow", &[deployments])?;
    match super::trash::prune_trash_kind(
        game_root,
        "cow",
        crate::settings::environment_trash_keep(),
    )
    {
        Ok((removed, bytes)) if removed > 0 =>
        {
            log_info!(
                "pruned {removed} old environment batch(es) from trash, {} freed",
                human_bytes(bytes)
            );
        }
        Ok(_) => {}
        Err(err) => log_warn!("could not prune old environment trash: {err}"),
    }
    return Ok(true);
}

/// Compare the environment against its manifest. Base links must still be
/// present, unchanged, and still linked; overlay files must match their hash.
pub(crate) fn verify_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowVerifyReport, AppError>
{
    return verify_environment_with(game_root, profile_name, HashDepth::Full);
}

/// Launch-time verification checks existence, size and mtime without re-reading
/// every byte. A full `environment verify` remains the explicit deep check; an
/// 18 GB environment otherwise spends minutes hashing before the game appears.
pub(crate) fn verify_environment_fast(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowVerifyReport, AppError>
{
    return verify_environment_with(game_root, profile_name, HashDepth::Quick);
}

fn read_manifest(game_root: &Path, profile: &str) -> Result<Option<CowManifest>, AppError>
{
    let path = manifest_path(game_root, profile);
    if !path.is_file()
    {
        return Ok(None);
    }
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read environment manifest {}", path.display()))?;
    let manifest = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid environment manifest {}: {err}", path.display())))?;
    return Ok(Some(manifest));
}

fn verify_environment_with(
    game_root: &Path,
    profile_name: &str,
    depth: HashDepth,
) -> Result<CowVerifyReport, AppError>
{
    let full_hash = depth.is_full();
    let root = environment_root(game_root, profile_name);
    let mut report = CowVerifyReport {
        profile: profile_name.to_string(),
        environment_root: root.display().to_string(),
        ok: true,
        recipe_sha256: String::new(),
        game_version: None,
        missing: Vec::new(),
        changed: Vec::new(),
        unexpected: Vec::new(),
        unsafe_unexpected: Vec::new(),
        notes: Vec::new(),
    };
    let Some(manifest) = read_manifest(game_root, profile_name)? else {
        report.ok = false;
        report.notes.push("environment manifest is missing".to_string());
        return Ok(report);
    };
    report.recipe_sha256 = manifest.recipe_sha256.clone();
    report.game_version = manifest.game_version.clone();
    // Overlay entries are recorded in load order, so the last entry for a path
    // is the one that landed. Earlier providers lost the conflict; verifying
    // their hashes against the winner reports a permanent false mismatch. An
    // overlay also retires the base entry for the same path.
    // Paths are one file whatever their spelling (see `entry_key`).
    let winners: std::collections::BTreeMap<String, &CowEntry> = manifest
        .overlay
        .iter()
        .filter(|entry| entry.kind == "overlay")
        .map(|entry| (entry_key(&entry.path), entry))
        .collect();
    for entry in &manifest.base
    {
        if winners.contains_key(&entry_key(&entry.path))
        {
            continue;
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if entry.kind != "link" && entry.kind != "copy" && entry.kind != "clone"
        {
            continue;
        }
        if is_volatile_environment_file(&entry.path)
        {
            continue;
        }
        let relative = entry.path.replace('/', "\\");
        let path = root.join(relative);
        if !path.exists()
        {
            report.missing.push(entry.path.clone());
            continue;
        }
        let metadata = match fs::metadata(&path)
        {
            Ok(metadata) => metadata,
            Err(_) => {
                report.missing.push(entry.path.clone());
                continue;
            }
        };
        // Copies carry a strong hash; a hash mismatch catches an in-place edit
        // even when size and mtime were preserved. Linked files necessarily
        // fall back to size/mtime/link-count (hashing the base is too costly).
        if full_hash
            && let Some(expected) = entry.sha256.as_deref()
        {
            match sha256_file(&path)
            {
                Ok(actual) if actual != expected => {
                    report.changed.push(entry.path.clone());
                    continue;
                }
                Err(_) => {
                    report.changed.push(entry.path.clone());
                    continue;
                }
                Ok(_) => {}
            }
            if metadata.len() != entry.bytes
            {
                report.changed.push(entry.path.clone());
                continue;
            }
        }
        else if !is_fast_entry_match(&path, entry, &metadata)
        {
            report.changed.push(entry.path.clone());
            continue;
        }
        if entry.kind == "link"
        {
            let current = link_count(&path).unwrap_or(0);
            let expected = entry.nlink.unwrap_or(1);
            if current < expected
            {
                report.changed.push(entry.path.clone());
            }
        }
    }
    for entry in winners.values()
    {
        if is_volatile_environment_file(&entry.path)
        {
            continue;
        }
        let relative = entry.path.replace('/', "\\");
        let path = root.join(relative);
        if !path.exists()
        {
            report.missing.push(entry.path.clone());
            continue;
        }
        if full_hash
        {
            match (entry.sha256.as_deref(), sha256_file(&path))
            {
                (Some(expected), Ok(actual)) if expected != actual => {
                    report.changed.push(entry.path.clone());
                }
                (Some(_), Err(_)) => report.changed.push(entry.path.clone()),
                _ => {}
            }
        }
        else
        {
            match fs::metadata(&path)
            {
                Ok(metadata) if is_fast_entry_match(&path, entry, &metadata) => {}
                _ => report.changed.push(entry.path.clone()),
            }
        }
    }
    // Inventory unexpected files, so an injected DLL/ASI cannot disappear from
    // verification just because it is not in the manifest.
    let expected: std::collections::BTreeSet<String> = manifest
        .base
        .iter()
        .chain(manifest.overlay.iter())
        .map(|entry| entry_key(&entry.path))
        .collect();
    if let Ok(files) = collect_files_recursive(&root)
    {
        for file in files
        {
            let Ok(relative) = file.strip_prefix(&root) else {
                continue;
            };
            let relative = relative_string(relative);
            if !expected.contains(&entry_key(&relative))
                && report.unexpected.len() < UNEXPECTED_ENTRY_LIMIT
            {
                note_unexpected_file(relative, &mut report);
            }
        }
    }
    report.unexpected.sort();
    report.unsafe_unexpected.sort();
    if !report.unexpected.is_empty()
    {
        report.notes.push(format!(
            "{} unexpected file(s) under the environment root; they are not part of the \
             manifest",
            report.unexpected.len()
        ));
    }
    if !report.unsafe_unexpected.is_empty()
    {
        report.notes.push(format!(
            "{} unexpected executable/runtime file(s) block verification: {}",
            report.unsafe_unexpected.len(),
            report.unsafe_unexpected.join(", ")
        ));
    }
    report.ok = report.missing.is_empty()
        && report.changed.is_empty()
        && report.unsafe_unexpected.is_empty();
    if !report.ok
    {
        log_warn!(
            "environment `{profile_name}` does not verify: missing={:?} changed={:?} unsafe_unexpected={:?}",
            report.missing,
            report.changed,
            report.unsafe_unexpected
        );
    }
    return Ok(report);
}

/// Record one unexpected environment file, flagging executable/runtime ones.
fn note_unexpected_file(relative: String, report: &mut CowVerifyReport)
{
    if is_unsafe_runtime_file(&relative)
    {
        report.unsafe_unexpected.push(relative.clone());
    }
    report.unexpected.push(relative);
}

/// Whether a launch holds the manager until the game exits.
#[derive(Clone, Copy)]
pub(crate) enum LaunchWait
{
    Wait,
    Detach,
}

impl LaunchWait
{
    fn is_waiting(self) -> bool
    {
        return matches!(self, LaunchWait::Wait);
    }
}

/// Build the environment a launch needs: one never built is built, one gone
/// stale (the profile or the game changed since) is rebuilt, and a current one
/// is launched as it is (`None`). The UI's Play and `launch-active` prepare an
/// environment the same way.
pub(crate) fn prepare_environment_for_launch(
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<CowBuildReport>, AppError>
{
    let status = environment_status(game_root, profile_name)?;
    if !status.built
    {
        return build_environment(game_root, profile_name).map(Some);
    }
    if status.stale || is_recorded_in_earlier_form(game_root, profile_name)
    {
        return rebuild_environment(game_root, profile_name).map(Some);
    }
    return Ok(None);
}

/// Whether the environment's inputs revision was recorded in the earlier form,
/// which hashed the profile's launch settings too. It is current only until
/// the launch binds a save vault to the profile, so a launch rebuilds it
/// first, recording the revision that binding leaves alone.
fn is_recorded_in_earlier_form(game_root: &Path, profile_name: &str) -> bool
{
    let recorded = read_manifest(game_root, profile_name)
        .ok()
        .flatten()
        .and_then(|manifest| manifest.inputs_revision);
    let Some(recorded) = recorded else {
        return false;
    };
    return super::profile_inputs_revision(game_root, profile_name).is_ok_and(|current| current != recorded);
}

/// Launch the environment's own executable. The environment must verify first,
/// so a tampered tree is never started. `wait` holds the manager until the game
/// exits (the usual play session); otherwise it reports the pid and returns.
pub(crate) fn launch_environment(
    game_root: &Path,
    profile_name: &str,
    wait: LaunchWait,
) -> Result<CowLaunchReport, AppError>
{
    return launch_environment_with_pid_hook(game_root, profile_name, wait, |_| Ok(()));
}

/// Launch the environment and invoke `on_spawn` with the game PID before
/// waiting. A managed save session uses this to persist process ownership
/// before the game can run; if the callback fails the child is terminated so an
/// untracked game cannot keep writing saves.
pub(crate) fn launch_environment_with_pid_hook(
    game_root: &Path,
    profile_name: &str,
    wait: LaunchWait,
    on_spawn: impl FnOnce(u32) -> Result<(), AppError>,
) -> Result<CowLaunchReport, AppError>
{
    let wait = wait.is_waiting();
    let status = environment_status(game_root, profile_name)?;
    // Verified, a tree that was never built reads as one that "does not
    // verify: no file details".
    if !status.built
    {
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` is not built yet; build it with `environment build {profile_name}`"
        )));
    }
    if status.stale
    {
        let reason = if status.game_version_changed
        {
            "the installed game version changed"
        }
        else
        {
            "the profile changed"
        };
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` is stale: {reason} since it was built; rebuild it before launching"
        )));
    }
    // A compatibility wrapper (Special K's local d3d9 install) is manager-owned
    // overlay state. Reinstall it before verification so a rebuild that
    // produced a fresh manifest is accepted, not rejected as an unexpected file.
    super::special_k_local::ensure_for_launch(game_root, profile_name)?;
    let verify = verify_environment_fast(game_root, profile_name)?;
    if !verify.ok
    {
        let detail = describe_verify(&verify);
        log_error!(
            "refused to launch environment `{profile_name}`: it does not verify: {detail}"
        );
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` does not verify: {detail}; run `environment verify \
             {profile_name}` and see the manager log for the full report"
        )));
    }
    let root = environment_root(game_root, profile_name);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path)?;
    let mut launch_args = profile.launch_args.clone();
    let policy = profile_online_policy(game_root, profile_name)?;
    let online_launch_gate_value_2 = online_launch_gate(game_root, profile_name, policy);
    launch_args.extend(online_launch_gate_value_2?);
    let mut child = launch_game_executable_with_launcher(GameLaunch {
        game_root: &root,
        variant: profile.variant.as_deref(),
        launcher: profile.launch_executable.as_deref(),
        args: &launch_args,
        env: &profile.launch_env,
    })?;
    let pid = child.id();
    if let Err(err) = on_spawn(pid)
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(err.context(format!(
            "record ownership of the launched game process {pid}"
        )));
    }
    let exit_code = if wait
    {
        let status = child
            .wait()
            .with_context(|| format!("wait for game process {pid}"))?;
        status.code()
    }
    else
    {
        None
    };
    return Ok(CowLaunchReport {
        profile: profile_name.to_string(),
        environment_root: root.display().to_string(),
        pid,
        exit_code,
    });
}

/// The file-level reason an environment failed verification, short enough for
/// a launch error and specific enough to name the first paths at fault.
fn describe_verify(report: &CowVerifyReport) -> String
{
    let mut parts = Vec::new();
    let mut add = |label: &str, items: &[String]|
    {
        if items.is_empty()
        {
            return;
        }
        let shown = items.iter().take(ERROR_SAMPLE_LIMIT).cloned().collect::<Vec<_>>().join(", ");
        let remainder = items.len().saturating_sub(ERROR_SAMPLE_LIMIT);
        if remainder == 0
        {
            parts.push(format!("{label}: {shown}"));
        }
        else
        {
            parts.push(format!("{label}: {shown} (+{remainder} more)"));
        }
    };
    add("missing", &report.missing);
    add("changed", &report.changed);
    add("unsafe unexpected", &report.unsafe_unexpected);
    if parts.is_empty()
    {
        return "no file details".to_string();
    }

    return parts.join("; ");
}

/// Unexpected content that can execute or change the running game, as opposed
/// to logs, caches and configuration a game legitimately creates.
fn is_unsafe_runtime_file(path: &str) -> bool
{
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase();
    let extension = name.rsplit('.').next().unwrap_or("");
    return matches!(
        extension,
        "exe"
            | "dll"
            | "asi"
            | "cs"
            | "cleo"
            | "sf"
            | "lua"
            | "vbs"
            | "js"
            | "bat"
            | "cmd"
            | "ps1"
            | "scr"
            | "cpl"
            | "ocx"
            | "sys"
            | "drv"
            | "msi"
    );
}

/// Files the game and its plugins rewrite during a normal session. A launch
/// appends to logs, writes crash dumps and saves settings, so hashing those
/// entries would make every successfully played environment fail the next
/// verification. They are still inventoried as unexpected content when
/// present; only their bytes are not an invariant.
fn is_volatile_environment_file(path: &str) -> bool
{
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase();
    let extension = name.rsplit('.').next().unwrap_or("");
    if matches!(extension, "log" | "dmp")
    {
        return true;
    }
    // Settings are saved by the program that reads them, during or after a
    // normal session: ReShade's ReShade.ini and preset, ENB's enbseries.ini,
    // ModLoader's modloader.ini, Saints Row 2's juiced.ini, a plugin's own
    // ini. Hashed, the first session that saved one stopped every later
    // launch. A loader proxy's ini stays an invariant: it decides what code
    // loads, and no session rewrites it.
    if extension == "ini"
    {
        return !is_loader_proxy_settings(&name);
    }
    return name == "debug.txt";
}

/// Whether an ini is a loader proxy's own settings, named after it: the
/// Ultimate ASI Loader as `dinput8.dll` reads `dinput8.ini`.
fn is_loader_proxy_settings(name: &str) -> bool
{
    let stem = name.strip_suffix(".ini").unwrap_or(name);
    return crate::constants::loader_proxy_file_names()
        .iter()
        .any(|proxy| proxy.strip_suffix(".dll") == Some(stem));
}

pub(crate) fn environment_status(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowStatus, AppError>
{
    let manifest = read_manifest(game_root, profile_name)?;
    // A manifest written before profile hashes were recorded cannot prove the
    // profile still matches, so it is stale until rebuilt once.
    let profile_stale = manifest
        .as_ref()
        .map(|manifest| match manifest.profile_hash.as_deref()
        {
            Some(expected) => profile_manifest_hash(game_root, profile_name).is_ok()
                && !super::integrity::is_profile_manifest_current(game_root, profile_name, expected),
            None => true,
        })
        .unwrap_or(false);
    // Skips, winners, root overrides, patches, a mod's own config and the
    // ModLoader priorities change what a run deploys without changing the
    // profile hash above.
    let inputs_changed = manifest
        .as_ref()
        .and_then(|manifest| manifest.inputs_revision.as_deref())
        .is_some_and(|expected| {
            return super::profile_inputs_revision(game_root, profile_name).is_ok()
                && !super::is_profile_inputs_revision_current(game_root, profile_name, expected);
        });
    let now_version = current_game_version(game_root);
    let game_version_changed = manifest
        .as_ref()
        .and_then(|manifest| {
            manifest
                .game_version
                .as_deref()
                .zip(now_version.as_deref())
                .map(|(built, current)| built != current)
        })
        .unwrap_or(false)
        || manifest
            .as_ref()
            .and_then(|manifest| manifest.game_generation)
            .zip(current_game_generation(game_root))
            .is_some_and(|(built, current)| built != current);
    let stale = profile_stale || inputs_changed || game_version_changed;
    let write_isolated = manifest
        .as_ref()
        .map(|manifest| manifest.write_isolated || manifest.stats.base.linked == 0)
        .unwrap_or(false);
    return Ok(CowStatus {
        profile: profile_name.to_string(),
        // A manifest without its root is an interrupted build: not built, so
        // Play builds it (the build discards the leftover manifest).
        built: manifest.is_some() && has_environment_hold(game_root, profile_name),
        stale,
        game_version_changed,
        environment_root: environment_root(game_root, profile_name)
            .display()
            .to_string(),
        write_isolated,
        manifest,
    });
}

fn current_game_version(game_root: &Path) -> Option<String>
{
    let info = super::game_compat::read_game_version_info(game_root)
        .ok()
        .flatten()?;
    let mut key = format!("{}:{}:{}", info.adapter, info.variant, info.display);
    if let Some(numeric) = info.numeric_version.as_deref()
    {
        key.push_str(&format!(":v{numeric}"));
    }
    if let Some(build) = info.build_id
    {
        key.push_str(&format!(":b{build}"));
    }
    return Some(key);
}

/// Identify the installed game version for the environment manifest. Only a
/// change between two recorded values counts, matching the game-update rule
/// used for mods.
fn current_game_generation(game_root: &Path) -> Option<u64>
{
    return super::game_compat::read_game_version_info(game_root)
        .ok()
        .flatten()
        .map(|info| info.generation);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the environment under judgment is what these name.
    const SAMPLE_PAGE_BYTES: usize = 4096;
    const SAMPLE_LOAD_ORDER: i32 = 100;
    const SAMPLE_SECOND_LOAD_ORDER: i32 = 200;
    const SAMPLE_OVERLAY_COUNT: usize = 3;
    const SAMPLE_OVERLAY_MIN: usize = 2;
    const SAMPLE_FILE_BYTES: u64 = 4;
    const SAMPLE_RECORD_SECS: u64 = 2;
    const SAMPLE_DISK_NEEDED: u64 = 256 * 1024 * 1024;
    const SAMPLE_DISK_AVAILABLE: u64 = 10 * 1024 * 1024;
    const SAMPLE_DISK_SHORTFALL_INPUT: u64 = 300 * 1024 * 1024;
    const SAMPLE_MTIME_SKEW_SECS: u64 = 5;
    const SAMPLE_TAMPER_XOR: u8 = 0xff;
    const SAMPLE_SEVEN_BYTE: u8 = 7;
    const SAMPLE_NINE_BYTE: u8 = 9;

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    fn fixture() -> PathBuf
    {
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-cow-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        fs::create_dir_all(root.join("models")).fixture("create models");
        fs::create_dir_all(root.join("data")).fixture("create data");
        fs::create_dir_all(root.join("modloader")).fixture("create modloader");
        fs::write(
            root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\nProfile = Default\n",
        )
        .fixture("write modloader ini");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("models").join("bar.img"), vec![SAMPLE_SEVEN_BYTE; SAMPLE_PAGE_BYTES])
            .fixture("write img");
        fs::write(root.join("data").join("base.dat"), b"base").fixture("write base");
        let source = state_directory(&root).join("library").join("m").join("source");
        fs::create_dir_all(source.join("payload")).fixture("create payload");
        fs::write(source.join("payload").join("mod.dat"), b"modded").fixture("write mod");
        fs::write(source.join("payload").join("new.dat"), b"new").fixture("write new");
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent")).fixture("create mod dir");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"data","kind":"modloader","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write config");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");
        return root;
    }

    #[test]
    fn builds_a_separate_root_and_leaves_the_base_alone()
    {
        let root = fixture();
        let base_before = sha256_file(&root.join("data").join("base.dat")).fixture("hash base");
        let report = build_environment(&root, "p").fixture("build");
        // Two payload files plus the activated modloader.ini.
        assert_eq!(report.stats.overlay_files, SAMPLE_OVERLAY_COUNT);
        let env = environment_root(&root, "p");
        assert_eq!(
            fs::read_to_string(env.join("data").join("mod.dat")).fixture("read overlay"),
            "modded"
        );
        assert_eq!(
            fs::read_to_string(env.join("data").join("new.dat")).fixture("read overlay"),
            "new"
        );
        assert_eq!(
            fs::read_to_string(env.join("data").join("base.dat")).fixture("read base"),
            "base"
        );
        assert_eq!(
            sha256_file(&root.join("data").join("base.dat")).fixture("hash base"),
            base_before
        );
        let ini = fs::read_to_string(env.join("modloader").join("modloader.ini"))
            .fixture("read environment ini");
        assert!(ini.contains("Profile = SAMM_p"), "{ini}");
        assert!(ini.contains("[Profiles.SAMM_p.Config]"), "{ini}");
        assert_eq!(
            report.stats.base.linked, 0,
            "the default build is isolated: no base file is hardlinked"
        );
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(verify.ok, "{verify:?}");
        assert_eq!(verify.recipe_sha256, report.recipe_sha256);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recipe_is_stable_across_isolation_modes()
    {
        let root = fixture();
        let isolated = build_environment(&root, "p").fixture("isolated build");
        delete_environment(&root, "p").fixture("delete");
        let copied = build_environment_with_options(
            &root,
            "p",
            CowBuildOptions {
                hardlink: false,
                hash_links: false,
                clone: false,
                force: ForceMode::Unforced,
            },
        )
        .fixture("copy build");
        assert!(isolated.recipe_sha256.starts_with("sha256:"));
        assert_eq!(
            isolated.recipe_sha256, copied.recipe_sha256,
            "the recipe describes the content, not the storage mode"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recipe_digest_ignores_entry_order_but_not_content()
    {
        let entry = |path: &str, sha: &str| CowEntry {
            path: path.to_string(),
            kind: "overlay".to_string(),
            bytes: SAMPLE_FILE_BYTES,
            modified_unix: 1,
            nlink: None,
            sha256: Some(sha.to_string()),
            mod_id: Some("m".to_string()),
        };
        let first = vec![entry("a.dat", "sha256:aa"), entry("b.dat", "sha256:bb")];
        let mut reordered = first.clone();
        reordered.reverse();
        assert_eq!(
            recipe_digest(Some("sha256:profile"), None, &[], &first),
            recipe_digest(Some("sha256:profile"), None, &[], &reordered)
        );
        let changed = vec![entry("a.dat", "sha256:aa"), entry("b.dat", "sha256:cc")];
        assert_ne!(
            recipe_digest(Some("sha256:profile"), None, &[], &first),
            recipe_digest(Some("sha256:profile"), None, &[], &changed)
        );
        assert_ne!(
            recipe_digest(Some("sha256:profile"), None, &[], &first),
            recipe_digest(Some("sha256:other"), None, &[], &first)
        );
        assert_ne!(
            recipe_digest(Some("sha256:profile"), Some("gta-sa:sa-1.0:1.0 US"), &[], &first),
            recipe_digest(Some("sha256:profile"), Some("gta-sa:sa-1.01:1.01 EU"), &[], &first)
        );
    }

    fn write_version_record(root: &Path, display: &str)
    {
        let path = state_directory(root).join("game").join("version.json");
        fs::create_dir_all(path.parent().fixture("version parent")).fixture("game dir");
        fs::write(
            &path,
            format!(
                r#"{{"version":1,"adapter":"gta-sa","variant":"sa-1.0","display":"{display}","detected_unix":1,"generation":1,"evidence":[]}}"#
            ),
        )
        .fixture("write version record");
    }

    #[test]
    fn a_game_update_the_version_label_does_not_show_marks_the_environment_stale()
    {
        // A patch to an install outside Steam changes the exe but not the
        // display label, and has no build id. The manager counts it as a game
        // update (a new generation), but the environment's version key did
        // not change, so it kept running its copy of the old game.
        let root = fixture();
        let path = state_directory(&root).join("game").join("version.json");
        fs::create_dir_all(path.parent().fixture("version parent")).fixture("game dir");
        let record = |fingerprint: &str, generation: u64| {
            return format!(
                r#"{{"version":1,"adapter":"gta-sa","variant":"sa-1.0","display":"1.0 US","detected_unix":1,"generation":{generation},"exe_fingerprint":"{fingerprint}","evidence":[]}}"#
            );
        };
        let record_value_2 = record("gta_sa.exe:1:1", 1);
        fs::write(&path, record_value_2).fixture("write version record");
        build_environment(&root, "p").fixture("build");
        assert!(!environment_status(&root, "p").fixture("status").stale);

        let record_value = record("gta_sa.exe:2:2", SAMPLE_RECORD_SECS);
        fs::write(&path, record_value).fixture("record the update");

        let status = environment_status(&root, "p").fixture("status after update");
        assert!(status.game_version_changed, "the game was updated");
        assert!(status.stale);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_game_version_change_marks_the_environment_stale()
    {
        let root = fixture();
        write_version_record(&root, "1.0 US");
        let report = build_environment(&root, "p").fixture("build");
        let manifest = read_manifest(&root, "p")
            .fixture("read manifest")
            .fixture("manifest");
        // The build's preflight detects the game it copies and records it, as
        // a run's does; the manifest names that game.
        assert!(manifest.game_version.is_some(), "the build records the game version");
        assert_eq!(manifest.game_version, current_game_version(&root));
        let status = environment_status(&root, "p").fixture("status");
        assert!(!status.stale);
        assert!(!status.game_version_changed);

        write_version_record(&root, "1.01 EU");
        let status = environment_status(&root, "p").fixture("status after update");
        assert!(status.game_version_changed);
        assert!(
            status.stale,
            "a game update invalidates the environment even with the same profile"
        );
        assert_eq!(report.profile, "p");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_base_modloader_folder_in_another_case_is_still_left_out()
    {
        // An environment leaves out the base install's ModLoader mod folders,
        // supplying only the profile's. The check matched `modloader` exactly,
        // so an install whose folder is `ModLoader` leaked every base mod
        // folder into the environment, where ModLoader loaded them.
        let root = fixture();
        fs::rename(root.join("modloader"), root.join("modloader-renaming")).fixture("rename");
        fs::rename(root.join("modloader-renaming"), root.join("ModLoader")).fixture("rename");
        fs::create_dir_all(root.join("ModLoader").join("stray")).fixture("create base mod");
        fs::write(root.join("ModLoader").join("stray").join("a.dff"), b"a").fixture("write base mod");

        build_environment(&root, "p").fixture("build");

        let environment = environment_root(&root, "p");
        assert!(
            !environment.join("ModLoader").join("stray").join("a.dff").exists(),
            "the base mod folder is left out"
        );
        assert!(
            environment.join("ModLoader").join("modloader.ini").is_file(),
            "the ini directly under it is kept"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_environment_carries_the_profiles_line_patches()
    {
        // A run applies the profile's line patches after every mod copy. The
        // environment build never did, so playing through the environment
        // ran the unpatched files.
        let root = fixture();
        let path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        profile.extra.insert(
            "patches".to_string(),
            serde_json::json!({
                "data/base.dat": [{"op": "replace-line", "match": "base", "line": "patched"}],
                "data/mod.dat": [{"op": "replace-line", "match": "modded", "line": "patched mod"}],
            }),
        );
        write_profile_json(&root, &profile).fixture("write profile");

        build_environment(&root, "p").fixture("build");

        let environment = environment_root(&root, "p");
        assert_eq!(
            fs::read_to_string(environment.join("data").join("base.dat")).fixture("read base"),
            "patched",
            "a patched base file"
        );
        assert_eq!(
            fs::read_to_string(environment.join("data").join("mod.dat")).fixture("read mod"),
            "patched mod",
            "a patched mod file"
        );
        assert_eq!(
            fs::read_to_string(root.join("data").join("base.dat")).fixture("read game base"),
            "base",
            "the game's own file is untouched"
        );
        assert!(verify_environment_fast(&root, "p").fixture("verify").ok, "the patched files verify");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn every_edit_a_run_honours_marks_the_environment_stale()
    {
        // Staleness compared only enabled ids, order, config paths and tree
        // hashes. A skip, a winner, a mod's own config or the ModLoader
        // priorities changed what a run deploys while the environment still
        // read as current, so Play launched the old files.
        let edits = stale_edit_cases();
        for (edit, apply) in edits
        {
            let root = fixture();
            build_environment(&root, "p").fixture("build");
            assert!(!environment_status(&root, "p").fixture("status").stale, "{edit}: fresh build");
            apply(&root);
            assert!(environment_status(&root, "p").fixture("status").stale, "{edit}: marks it stale");
            fs::remove_dir_all(&root).fixture("remove fixture");
        }
    }

/// One profile edit per run-honoured input, each applied to a built environment.
// the fixtures are heterogeneous closures, so the call is deliberately an
// indirect one through a boxed trait object
type PathEdit<'a> = (&'a str, Box<dyn Fn(&Path)>);

/// Every edit a run honours, paired with how to apply it.
fn stale_edit_cases() -> Vec<PathEdit<'static>>
{
    return vec![
        (
            "skip a file",
            Box::new(|root: &Path| {
                crate::workspace::set_profile_skip_file(root, "p", "mod.dat", ProfileModActivation::Enabled).fixture("skip");
            }),
        ),
        (
            "choose a winner",
            Box::new(|root: &Path| {
                crate::workspace::set_profile_winner(root, "p", "data/mod.dat", Some("m")).fixture("winner");
            }),
        ),
        (
            "turn the mod's config off",
            Box::new(|root: &Path| {
                let path = state_directory(root).join("mods").join("m").join("mod.json");
                let text = fs::read_to_string(&path).fixture("read config");
                fs::write(&path, text.replace(r#""enabled":true,"install_roots""#, r#""enabled":false,"install_roots""#))
                    .fixture("write config");
            }),
        ),
        (
            "set a ModLoader priority",
            Box::new(|root: &Path| {
                crate::workspace::write_modloader_overrides(
                    &state_directory(root),
                    "p",
                    &BTreeMap::from([("m".to_string(), 0)]),
                )
                .fixture("write overrides");
            }),
        ),
    ];
}

    #[test]
    fn status_detects_a_profile_changed_since_the_build()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        assert!(!environment_status(&root, "p").fixture("status").stale);
        let path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        profile.mods[0].load_order = SAMPLE_SECOND_LOAD_ORDER;
        write_profile_json(&root, &profile).fixture("write profile");
        let status = environment_status(&root, "p").fixture("status");
        assert!(status.stale);
        let error = launch_environment(&root, "p", LaunchWait::Detach).expect_err("stale launch");
        assert!(format!("{error}").contains("stale"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn verify_reports_an_edited_overlay()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        fs::write(environment_root(&root, "p").join("data").join("mod.dat"), b"tampered")
            .fixture("tamper");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(!verify.ok);
        assert!(verify.changed.contains(&"data/mod.dat".to_string()));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn verify_uses_the_winning_overlay_and_retires_shadowed_base_entries()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let mut manifest = read_manifest(&root, "p")
            .fixture("read manifest")
            .fixture("manifest");
        let winner = manifest
            .overlay
            .iter()
            .find(|entry| entry.path == "data/mod.dat")
            .fixture("winner entry")
            .clone();
        let mut loser = winner.clone();
        loser.sha256 = Some("sha256:deadbeef".to_string());
        loser.mod_id = Some("lost-provider".to_string());
        // Record the losing provider ahead of the winner, as build order does.
        manifest.overlay.insert(0, loser);
        // A base file with the same target was replaced by the overlay; its
        // original identity must not be verified against the winner either.
        manifest.base.push(CowEntry {
            path: "data/mod.dat".to_string(),
            kind: "copy".to_string(),
            bytes: 1,
            modified_unix: 1,
            nlink: None,
            sha256: Some("sha256:deadbeef".to_string()),
            mod_id: None,
        });
            let manifest_path_value_3 = manifest_path(&root, "p");
        fs::write(
            manifest_path_value_3,
            serde_json::to_string_pretty(&manifest).fixture("serialize manifest"),
        )
        .fixture("write manifest");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(verify.ok, "changed: {:?}", verify.changed);
        assert!(verify.changed.is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn verify_ignores_logs_and_crash_dumps_the_game_writes()
    {
        let root = fixture();
        fs::write(root.join("game.log"), b"first session").fixture("write base log");
        fs::write(root.join("crash.dmp"), b"first dump").fixture("write base dump");
        fs::write(root.join("juiced.ini"), b"[Main]\nFPS=0").fixture("write game config");
        fs::write(root.join("debug.txt"), b"first run").fixture("write debug log");
        build_environment(&root, "p").fixture("build");
        let env = environment_root(&root, "p");
        fs::write(env.join("game.log"), b"second session").fixture("append log");
        fs::write(env.join("crash.dmp"), b"second dump").fixture("replace dump");
        fs::write(env.join("juiced.ini"), b"[Main]\nFPS=1").fixture("rewrite game config");
        fs::write(env.join("debug.txt"), b"second run").fixture("append debug log");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(verify.ok, "changed: {:?}", verify.changed);
        assert!(verify.changed.is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn unexpected_executable_content_blocks_verification()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let injected = environment_root(&root, "p").join("evil.asi");
        fs::write(&injected, b"payload").fixture("inject");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(!verify.ok);
        assert_eq!(verify.unsafe_unexpected, vec!["evil.asi".to_string()]);
        assert!(verify.unexpected.contains(&"evil.asi".to_string()));
        assert!(verify
            .notes
            .iter()
            .any(|note| note.contains("block verification")));

        // A log/cache file is reported but does not block.
        fs::remove_file(&injected).fixture("remove injected");
        fs::write(
            environment_root(&root, "p").join("game.log"),
            b"log",
        )
        .fixture("log");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(verify.ok);
        assert_eq!(verify.unsafe_unexpected.len(), 0);
        assert!(verify.unexpected.contains(&"game.log".to_string()));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn clone_mode_isolates_writes_from_the_base()
    {
        let root = fixture();
        let base = root.join("models").join("bar.img");
        let original = fs::read(&base).fixture("read base");
        let report = build_environment_with_options(
            &root,
            "p",
            CowBuildOptions {
                hardlink: false,
                hash_links: false,
                clone: true,
                force: ForceMode::Unforced,
            },
        )
        .fixture("build");
        assert_eq!(
            report.stats.base.linked, 0,
            "clone mode must not leave hardlinks"
        );
        // Block cloning is used where the volume supports it; otherwise the
        // asset is copied. Either way the environment must not share an inode.
        let status = environment_status(&root, "p").fixture("status");
        assert!(status.write_isolated);
        let environment_file = environment_root(&root, "p")
            .join("models")
            .join("bar.img");
        assert!(environment_file.is_file());
        // Writing through the environment must not reach the base file.
        fs::write(&environment_file, vec![SAMPLE_NINE_BYTE; SAMPLE_PAGE_BYTES]).fixture("write through environment");
        assert_eq!(fs::read(&base).fixture("read base"), original);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn hash_links_records_and_verifies_hardlinked_base_files()
    {
        let root = fixture();
        let report = build_environment_with_options(
            &root,
            "p",
            CowBuildOptions {
                hardlink: true,
                hash_links: true,
                clone: false,
                force: ForceMode::Unforced,
            },
        )
        .fixture("build");
        assert!(report.stats.base.linked >= 1);
        let manifest = read_manifest(&root, "p")
            .fixture("manifest")
            .fixture("written manifest");
        let linked = manifest
            .base
            .iter()
            .find(|entry| entry.path.ends_with("bar.img"))
            .fixture("linked image");
        assert_eq!(linked.kind, "link");
        assert!(
            linked.sha256.is_some(),
            "--hash-links records a hash for hardlinked files"
        );
        assert!(verify_environment(&root, "p").fixture("verify").ok);
        // An in-place write through the environment reaches the shared inode.
        fs::write(
            environment_root(&root, "p").join("models").join("bar.img"),
            vec![SAMPLE_NINE_BYTE; SAMPLE_PAGE_BYTES],
        )
        .fixture("tamper link");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(!verify.ok);
        assert!(verify.changed.iter().any(|path| path.ends_with("bar.img")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn disk_space_shortfall_reserves_room_and_reports_both_sides()
    {
        assert!(disk_space_shortfall(0, SAMPLE_DISK_SHORTFALL_INPUT).is_none());
        let (needed, available) = disk_space_shortfall(0, SAMPLE_DISK_AVAILABLE)
            .expect("the reserve alone can fail");
        assert_eq!(needed, SAMPLE_DISK_NEEDED);
        assert_eq!(available, SAMPLE_DISK_AVAILABLE);
        assert!(
            disk_space_shortfall(u64::MAX, 0).is_some(),
            "saturating arithmetic does not wrap to a false pass"
        );
        assert!(free_space_bytes(&env::temp_dir()).is_some());
    }

    #[test]
    fn a_failed_build_staging_tree_is_removed()
    {
        let root = fixture();
        let staging = deployment_directory(&root, "p").join(".building-test");
        fs::create_dir_all(&staging).fixture("staging");
        fs::write(staging.join("partial.bin"), b"partial").fixture("partial");
        {
            let _cleanup = StagingCleanup {
                path: staging.clone(),
                armed: true,
            };
        }
        assert!(!staging.exists(), "an armed guard removes the partial tree");

        fs::create_dir_all(&staging).fixture("staging again");
        {
            let mut cleanup = StagingCleanup {
                path: staging.clone(),
                armed: true,
            };
            cleanup.armed = false;
        }
        assert!(staging.exists(), "a successful build keeps its moved tree");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn build_reports_file_progress_to_the_caller()
    {
        let root = fixture();
        // the callback runs on this thread inside the test body, and a runtime cell is the simplest way to collect from it
        let seen = std::cell::RefCell::new(Vec::new());
        let callback = |progress: CowBuildProgress| {
            seen.borrow_mut().push(progress);
        };
        // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
        let callback_ref: &dyn Fn(CowBuildProgress) = &callback;
        let report = build_environment_with_options_and_progress(
            &root,
            "p",
            CowBuildOptions::default(),
            Some(callback_ref),
        )
        .fixture("build");
        let seen = seen.into_inner();
        assert!(seen.iter().any(|progress| progress.phase == "base"));
        assert!(seen.iter().any(|progress| progress.phase == "overlay"));
        let last = seen.last().fixture("progress was reported");
        assert_eq!(last.phase, "finalizing");
        assert_eq!(last.files_done, last.files_total);
        assert!(last.files_total >= report.stats.base.files);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_interrupted_build_manifest_does_not_block_a_retry()
    {
        let root = fixture();
        let deployments = deployment_directory(&root, "p");
        fs::create_dir_all(&deployments).expect("create deployments");
        // A build writes the manifest before renaming staging into place. A
        // crash in that window leaves a manifest whose root never appeared.
        fs::write(
            deployments.join("environment.json"),
            "{\"version\":1,\"partial\":true}",
        )
        .expect("write interrupted manifest");
        let report = build_environment(&root, "p").expect("build after interruption");
        assert!(Path::new(&report.environment_root).is_dir());
        let manifest = read_manifest(&root, "p")
            .expect("read manifest")
            .expect("manifest exists");
        assert_eq!(manifest.recipe_sha256, report.recipe_sha256);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn building_twice_is_refused_without_touching_the_first()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let error = build_environment(&root, "p").expect_err("second build");
        assert!(format!("{error}").contains("already exists"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn rebuild_keeps_the_old_environment_in_trash()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let report = rebuild_environment(&root, "p").fixture("rebuild");
        assert!(report.stats.overlay_files >= SAMPLE_OVERLAY_MIN);
        assert!(verify_environment(&root, "p").fixture("verify").ok);
        let trash = state_directory(&root).join("trash");
        assert!(trash.is_dir());
        assert!(fs::read_dir(&trash)
            .fixture("read trash")
            .next()
            .is_some());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_overlay_replaces_a_base_file_spelled_in_another_case()
    {
        // The game ships data/Mod.dat; the mod places data/mod.dat. On a
        // case-insensitive file system that is one file, and the overlay
        // replaced it, but the manifest kept the base entry beside the
        // overlay, so every verify reported the file as changed.
        let root = fixture();
        fs::write(root.join("data").join("Mod.dat"), b"vanilla").fixture("write base");

        build_environment(&root, "p").fixture("build");
        let report = verify_environment(&root, "p").fixture("verify");

        assert!(report.changed.is_empty(), "changed: {:?}", report.changed);
        assert!(report.unexpected.is_empty(), "unexpected: {:?}", report.unexpected);
        assert!(report.ok, "{report:?}");
        let manifest = read_manifest(&root, "p").fixture("read").fixture("manifest");
        assert!(
            manifest
                .base
                .iter()
                .all(|entry| !entry.path.eq_ignore_ascii_case("data/mod.dat")),
            "the overlay owns the path"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_disabled_in_its_own_config_stays_out_of_the_environment()
    {
        // A run deploys nothing from a mod whose mod.json says enabled:false.
        // The run plan an environment is built from checked only the review
        // gate, so the environment received that mod's files anyway.
        let root = fixture();
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        let mut config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config_path).fixture("read config"))
                .fixture("parse config");
        config["enabled"] = serde_json::Value::Bool(false);
        fs::write(&config_path, config.to_string()).fixture("write config");

        build_environment(&root, "p").fixture("build");

        let environment = environment_root(&root, "p");
        assert!(!environment.join("data").join("mod.dat").exists());
        assert!(!environment.join("data").join("new.dat").exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_adopted_modloader_folder_is_part_of_the_environment()
    {
        // An adopted mod is deployed in place: its files under modloader/
        // are its source, so the run plan does not copy them. The base walk
        // left out every modloader/<folder> the profile did not place, so the
        // environment launched without the adopted mod and still verified.
        let root = fixture();
        fs::create_dir_all(root.join("modloader").join("Adopted")).fixture("create live mod");
        fs::write(root.join("modloader").join("Adopted").join("x.dff"), b"adopted")
            .fixture("write live mod");
        crate::workspace::adopt::apply_adopt(&root, "p", Activation::LeaveInactive, ProfileMerge::Merge).fixture("adopt");

        build_environment(&root, "p").fixture("build");

        assert_eq!(
            fs::read(environment_root(&root, "p").join("modloader").join("Adopted").join("x.dff"))
                .fixture("the adopted mod is in the environment"),
            b"adopted"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_failed_rebuild_never_costs_the_previous_environment()
    {
        // A rebuild trashes the deployment folder before building. A failed
        // build left an empty deployment folder; the next rebuild trashed that
        // as a newer "environment" batch and pruning (keep 1) then deleted
        // the real previous environment, game-written files included.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let profile = state_directory(&root).join("profiles").join("p.json");
        let saved = fs::read(&profile).fixture("read profile");
        fs::remove_file(&profile).fixture("make the rebuild fail");
        let _ = rebuild_environment(&root, "p");
        // What a build that fails after creating its folder leaves behind.
        let deployment_directory_value_2 = deployment_directory(&root, "p");
        fs::create_dir_all(deployment_directory_value_2).fixture("leftover folder");
        fs::write(&profile, saved).fixture("restore the profile");

        rebuild_environment(&root, "p").fixture("rebuild");

        let trash = state_directory(&root).join("trash");
        let kept = collect_files_recursive(&trash)
            .unwrap_or_default()
            .iter()
            .any(|file| file.file_name().is_some_and(|name| name == "environment.json"));
        assert!(kept, "the previous environment is still restorable from trash");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_interrupted_build_is_not_an_environment()
    {
        // A build writes its manifest, then renames staging into place. When
        // the rename failed (a scanner holding a new exe), the manifest stayed:
        // status read it as a built environment, so Play never rebuilt it, and
        // the next rebuild trashed it as the newest environment, so pruning
        // deleted the real previous one with the files the game wrote there.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        fs::write(environment_root(&root, "p").join("written-by-game.txt"), b"keep")
            .fixture("game writes into the environment");
        let manifest_path_value_2 = manifest_path(&root, "p");
        let manifest = fs::read(manifest_path_value_2).fixture("read manifest");
        // A rebuild moves the current environment to the trash before it
        // builds; one interrupted after that leaves only the trashed copy.
        let deployments = deployment_directory(&root, "p");
        super::super::trash::move_paths_to_trash(&root, "cow", std::slice::from_ref(&deployments))
            .fixture("the rebuild trashes the current environment");
        // What a build interrupted between its manifest and its rename leaves.
        fs::create_dir_all(&deployments).fixture("leftover folder");
        let manifest_path_value = manifest_path(&root, "p");
        fs::write(manifest_path_value, manifest).fixture("leftover manifest");

        assert!(
            !environment_status(&root, "p").fixture("status").built,
            "a manifest without its root is not a built environment"
        );
        rebuild_environment(&root, "p").fixture("rebuild");

        let trash = state_directory(&root).join("trash");
        let kept = collect_files_recursive(&trash)
            .unwrap_or_default()
            .iter()
            .any(|file| file.file_name().is_some_and(|name| name == "written-by-game.txt"));
        assert!(kept, "the previous environment is still restorable from trash");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn launch_refuses_a_tampered_environment()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        fs::write(environment_root(&root, "p").join("data").join("mod.dat"), b"tampered")
            .fixture("tamper");
        let error = launch_environment(&root, "p", LaunchWait::Detach).expect_err("tampered launch");
        assert!(format!("{error}").contains("does not verify"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn fast_verification_accepts_a_touched_but_unchanged_environment()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let path = environment_root(&root, "p").join("data").join("mod.dat");
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .fixture("open overlay");
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(SAMPLE_MTIME_SKEW_SECS))
            .fixture("touch overlay");
        let report = verify_environment_fast(&root, "p").fixture("fast verify");
        assert!(report.ok, "changed: {:?}", report.changed);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn fast_verification_hashes_a_same_size_change_when_the_mtime_moved()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let path = environment_root(&root, "p").join("data").join("mod.dat");
        let mut tampered = fs::read(&path).fixture("read overlay");
        tampered[0] ^= SAMPLE_TAMPER_XOR;
        fs::write(&path, &tampered).fixture("tamper same size");
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .fixture("open overlay");
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(SAMPLE_MTIME_SKEW_SECS))
            .fixture("touch overlay");
        let report = verify_environment_fast(&root, "p").fixture("fast verify");
        assert!(!report.ok);
        assert!(report.changed.iter().any(|entry| entry == "data/mod.dat"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn launches_a_verified_environment()
    {
        let root = fixture();
        let command = std::env::var_os("COMSPEC")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32\cmd.exe"));
        fs::copy(&command, root.join("gta_sa.exe")).fixture("copy cmd.exe fixture");
        let profile_path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&profile_path).fixture("read profile");
        profile.launch_executable = Some("gta_sa.exe".to_string());
        profile.launch_args = vec!["/c".to_string(), "exit 0".to_string()];
        write_profile_json(&root, &profile).fixture("rewrite profile");
        build_environment(&root, "p").fixture("build");
        let report = launch_environment(&root, "p", LaunchWait::Wait).fixture("launch");
        assert_eq!(report.exit_code, Some(0));
        assert!(report.pid > 0);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn no_environment_is_built_from_a_game_folder_a_run_has_modded()
    {
        // An environment copies the game folder as its vanilla base. A run
        // not cleaned up yet has its mod files there, so the environment
        // carried another run's mods it was never configured with, and kept
        // them after that run's cleanup restored the game folder.
        let root = fixture();
        let journals = state_directory(&root).join("journals");
        fs::create_dir_all(&journals).fixture("create journals");
        let apply_run = |name: &str| {
            let journal = journals.join(name);
            fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
            crate::planning::record_deploy_event(&root, "prepared", "other", &journal).fixture("record prepare");
            return journal;
        };
        let clean_up = |journal: &Path| {
            crate::planning::record_deploy_event(&root, "rolled-back", "", journal).fixture("record cleanup");
        };

        let first = apply_run("run-other-1.journal");
        let built = build_environment(&root, "p");
        assert!(built.is_err(), "no build over an applied run");
        assert!(!environment_status(&root, "p").fixture("status").built);
        clean_up(&first);
        build_environment(&root, "p").fixture("build once the run is cleaned up");

        let second = apply_run("run-other-2.journal");
        let rebuilt = rebuild_environment(&root, "p");
        assert!(rebuilt.is_err(), "no rebuild over an applied run");
        assert!(
            environment_status(&root, "p").fixture("status").built,
            "the refused rebuild leaves the existing environment in place"
        );
        clean_up(&second);
        rebuild_environment(&root, "p").fixture("rebuild once the run is cleaned up");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_environment_renders_a_code_page_modloader_ini_in_its_own_encoding()
    {
        // ModLoader writes modloader.ini in the system code page. An
        // environment's copy was read only as UTF-8, so a Russian install's
        // Cyrillic folder names failed the environment's ModLoader render.
        let root = fixture();
        let environment = root.join("environment-under-test");
        let ini = environment.join("modloader").join("modloader.ini");
        fs::create_dir_all(ini.parent().fixture("parent")).fixture("create fixture");
        // literal: allow: the fixture bytes are a Cyrillic folder name as CP1251 writes it
        let cyrillic_name: &[u8] = &[0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4];
        let mut bytes: Vec<u8> = b"[Folder.Config]\r\nProfile = Default\r\n\r\n[Profiles.Default.Priority]\r\n".to_vec();
        bytes.extend(cyrillic_name);
        bytes.extend(b" = 80\r\n");
        fs::write(&ini, &bytes).fixture("write fixture");

        let build = EnvironmentBuild {
            root: &environment,
            game_root: &root,
            profile_name: "p",
        };
        let entry = activate_environment_modloader(&build, &[]).fixture("render the environment's profile");

        assert!(entry.is_some(), "the environment's ModLoader profile is rendered");
        let written = fs::read(&ini).fixture("read the rendered ini");
        assert!(
            written.windows(cyrillic_name.len()).any(|window| window == cyrillic_name),
            "the folder name keeps its CP1251 bytes"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn settings_the_game_and_its_plugins_save_do_not_stop_the_next_launch()
    {
        // ReShade rewrites ReShade.ini and the active preset as the player
        // tunes it, ENB saves enbseries.ini from its menu, and a plugin saves
        // its own ini (a windowed-mode ASI on exit). Verification hashed each
        // one as an invariant, so after one session the environment no longer
        // verified, every launch refused it, and only a rebuild (which threw
        // the settings away) started the game again. An ASI loader's own ini
        // decides what code loads and nothing a session runs rewrites it, so it
        // still counts.
        let root = fixture();
        fs::create_dir_all(root.join("scripts")).fixture("create scripts");
        let settings = ["ReShade.ini", "MyPreset.ini", "enbseries.ini", "scripts/wndmode.ini"];
        for name in settings
        {
            fs::write(root.join(name), b"[Settings]\nValue=0\n").fixture("write a settings file");
        }
        fs::write(root.join("dinput8.ini"), b"[globalsets]\nloadplugins=1\n").fixture("write the loader ini");
        build_environment(&root, "p").fixture("build");
        let env = environment_root(&root, "p");
        for name in settings
        {
            fs::write(env.join(name), b"[Settings]\nValue=1\n").fixture("save settings in game");
        }

        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(verify.ok, "changed: {:?}", verify.changed);
        let quick = verify_environment_fast(&root, "p").fixture("verify before launch");
        assert!(quick.ok, "the launch check passes: {:?}", quick.changed);

        fs::write(env.join("dinput8.ini"), b"[globalsets]\nloadplugins=0\n").fixture("edit the loader ini");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(!verify.ok, "the loader ini is still an invariant");
        assert_eq!(verify.changed, vec!["dinput8.ini".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_launch_prepares_an_environment_never_built_or_gone_stale()
    {
        // The UI's Play builds an environment never built and rebuilds a
        // stale one before launching. `launch-active` (Steam's "Last
        // profile") launched without either: a never-built environment was
        // refused as one that "does not verify: no file details", and a
        // profile changed since its build stayed unplayable from Steam.
        let root = fixture();
        let refused = launch_environment(&root, "p", LaunchWait::Detach)
            .expect_err("a never-built environment is not launched")
            .to_string();
        assert!(refused.contains("not built"), "{refused}");

        let prepared = prepare_environment_for_launch(&root, "p").fixture("prepare");
        assert!(prepared.is_some(), "a never-built environment is built");
        assert!(environment_status(&root, "p").fixture("status").built);
        assert!(prepare_environment_for_launch(&root, "p").fixture("prepare").is_none(), "a current one is launched as it is");

        let path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        profile.mods.first_mut().fixture("a member").enabled = false;
        write_profile_json(&root, &profile).fixture("change the profile");
        assert!(environment_status(&root, "p").fixture("status").stale);
        assert!(prepare_environment_for_launch(&root, "p").fixture("prepare").is_some(), "a stale one is rebuilt");
        assert!(!environment_status(&root, "p").fixture("status").stale);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_launch_setting_does_not_make_the_environment_stale()
    {
        // Staleness hashed the profile file whole, so a setting only a launch
        // reads made a built environment stale: the save vault the first
        // environment launch binds to the profile was written, and that
        // launch then refused its own environment ("the profile changed since
        // it was built"). Launch arguments, the display title and the online
        // policy did the same. What a deployment reads still does.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        profile.launch_args = vec!["-windowed".to_string()];
        profile.extra.insert("save_set".to_string(), serde_json::json!("vault-p"));
        profile.extra.insert("display_name".to_string(), serde_json::json!("Racing"));
        profile.extra.insert("online_policy".to_string(), serde_json::json!("single-player"));
        write_profile_json(&root, &profile).fixture("write launch settings");
        assert!(!environment_status(&root, "p").fixture("status").stale, "launch settings deploy nothing");

        profile.extra.insert("skip_files".to_string(), serde_json::json!(["mod.dat"]));
        write_profile_json(&root, &profile).fixture("skip a file");
        assert!(environment_status(&root, "p").fixture("status").stale, "a skipped file changes what deploys");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_environment_recorded_in_the_earlier_revision_form_is_rebuilt_before_a_launch()
    {
        // An environment built before launch settings were left out of the
        // revision recorded the whole profile file. That revision still
        // counts, but the save vault a launch binds would make it stale part
        // way through the launch, so preparing the launch rebuilds it first.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let mut manifest = read_manifest(&root, "p").fixture("read manifest").fixture("manifest");
        let earlier = super::super::inputs_revision::earlier_profile_inputs_revision(&root, "p");
        manifest.inputs_revision = Some(earlier.fixture("earlier revision"));
        write_manifest_file(&root, "p", &manifest).fixture("record the earlier revision");
        assert!(!environment_status(&root, "p").fixture("status").stale, "an earlier revision still counts");

        let rebuilt = prepare_environment_for_launch(&root, "p").fixture("prepare");
        assert!(rebuilt.is_some(), "rebuilt to record the current form");
        let again = prepare_environment_for_launch(&root, "p").fixture("prepare again");
        assert!(again.is_none(), "current once rebuilt");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn an_edit_to_a_mod_used_in_place_makes_its_environment_stale()
    {
        // A dev link or an adopted folder is used where it lies, not copied
        // into the library, so no import record changes when it is edited.
        // The inputs revision hashed only the import record, and an edited
        // dev folder left the environment current: a launch ran the code the
        // environment was built with, though a dev link promises the next run
        // picks up its edits.
        let root = fixture();
        let work = root.join("devwork").join("m");
        fs::create_dir_all(work.join("payload")).fixture("create work folder");
        fs::write(work.join("payload").join("mod.dat"), b"modded").fixture("write work file");
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        let config = serde_json::json!({
            "version": 1, "id": "m", "package": work.display().to_string(), "source_root": work.display().to_string(), "enabled": true,
            "install_roots": [{"source": "payload", "target": "data", "kind": "modloader", "enabled": true, "optional": false}]
        });
        fs::write(&config_path, config.to_string()).fixture("point the mod at its work folder");
        build_environment(&root, "p").fixture("build");
        assert!(!environment_status(&root, "p").fixture("status").stale, "just built");

        fs::write(work.join("payload").join("mod.dat"), b"modded again, longer").fixture("edit the work file");

        assert!(environment_status(&root, "p").fixture("status").stale, "the edit is not in the environment");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// The `ModLoader` folder the second fixture mod installs into.
    const CAR_FOLDER: &str = "200_car";
    /// The second fixture mod's place in the load order, after `m`.
    const CAR_LOAD_ORDER: i32 = 200;

    #[test]
    fn refreshing_after_disabling_a_modloader_mod_makes_the_environment_current()
    {
        // `environment refresh` re-rendered modloader.ini for a disabled mod
        // but never recorded the profile it rendered: the environment stayed
        // stale and its launch refused ("the profile changed since it was
        // built"). Nor did the ini switch the mod off: its folder, copied
        // into the environment at build, kept loading. Disabling a ModLoader
        // mod is what the refresh is for.
        let root = fixture();
        add_car_mod(&root, Enabled::Yes);
        build_environment(&root, "p").fixture("build");
        set_car_enabled(&root, Enabled::No);
        assert!(environment_status(&root, "p").fixture("status").stale, "disabling changes the profile");

        let refreshed = refresh_environment_modloader(&root, "p").fixture("refresh");
        let ini = fs::read_to_string(environment_root(&root, "p").join("modloader").join("modloader.ini"))
            .fixture("read the environment ini");

        assert_eq!(refreshed.rebuild_reason, None, "the environment holds everything the profile places");
        assert!(!environment_status(&root, "p").fixture("status").stale, "current once refreshed");
        let ignored = ini.split("[Profiles.SAMM_p.IgnoreMods]").nth(1).unwrap_or_default();
        assert!(ignored.lines().any(|line| line.trim() == CAR_FOLDER), "{ini}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Switch the `car` mod on or off in the profile.
    fn set_car_enabled(root: &Path, enabled: Enabled)
    {
        let path = state_directory(root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        for member in profile.mods.iter_mut().filter(|member| member.id == "car")
        {
            member.enabled = enabled == Enabled::Yes;
        }
        write_profile_json(root, &profile).fixture("toggle car");
    }

    #[test]
    fn refreshing_after_adding_a_mod_keeps_the_environment_stale()
    {
        // A mod added since the build has no files in the environment; only
        // a rebuild copies them, so a refresh must not call it current.
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        add_car_mod(&root, Enabled::Yes);

        let refreshed = refresh_environment_modloader(&root, "p").fixture("refresh");

        assert!(refreshed.rebuild_reason.is_some(), "a rebuild is needed");
        assert!(environment_status(&root, "p").fixture("status").stale, "the added mod is missing");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Whether a fixture mod is enabled in the profile.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Enabled
    {
        Yes,
        No,
    }

    /// Add a second mod, `car`, whose one model installs into its own
    /// `ModLoader` folder.
    fn add_car_mod(root: &Path, enabled: Enabled)
    {
        let source = state_directory(root).join("library").join("car").join("source");
        fs::create_dir_all(source.join("Car")).fixture("create car payload");
        fs::write(source.join("Car").join("car.dff"), b"dff").fixture("write car model");
        let config_path = state_directory(root).join("mods").join("car").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent")).fixture("create car mod dir");
        let escaped_source = source.display().to_string().replace('\\', "\\\\");
        let config = format!(
            r#"{{"version":1,"id":"car","package":"car.zip","source_root":"{escaped_source}","enabled":true,"install_roots":[{{"source":"Car","target":"modloader/{CAR_FOLDER}","kind":"modloader","enabled":true,"optional":false}}]}}"#
        );
        fs::write(&config_path, config).fixture("write car config");
        let path = state_directory(root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        profile.mods.push(ProfileModEntry {
            id: "car".to_string(),
            enabled: enabled == Enabled::Yes,
            load_order: CAR_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(root, &profile).fixture("add car to the profile");
    }

    /// The fixture mod's library at import: `payload/mod.dat` and
    /// `payload/new.dat`, nine bytes.
    const IMPORTED_FILES: usize = 2;
    const IMPORTED_BYTES: u64 = 9;

    #[test]
    fn an_environment_is_not_built_from_a_profile_a_run_would_refuse()
    {
        // A native run refuses a profile whose mod library lost files since
        // the import ("library drifted"), as it refuses every preflight
        // blocker. An environment build ran no preflight: it copied what was
        // left, the mod went half-installed into an environment that called
        // itself current, and the launch went ahead.
        let root = fixture();
        let library = state_directory(&root).join("library").join("m");
        let record = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "file_count": IMPORTED_FILES,
            "total_bytes": IMPORTED_BYTES,
        });
        fs::write(library.join("import.json"), record.to_string()).fixture("record the import");
        build_environment(&root, "p").fixture("a whole library builds");
        delete_environment(&root, "p").fixture("remove the environment");
        fs::remove_file(library.join("source").join("payload").join("new.dat")).fixture("lose a library file");

        let refused = build_environment(&root, "p");

        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("library drifted"), "{message}");
        assert!(!environment_root(&root, "p").exists(), "nothing is built");
        let forced = CowBuildOptions {
            force: ForceMode::Forced,
            ..CowBuildOptions::default()
        };
        build_environment_with_options(&root, "p", forced).fixture("forced, the build goes ahead");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_rebuild_keeps_the_script_saves_written_during_play()
    {
        // CLEO keeps a script's state for each game save slot in
        // CLEO/cleo_saves, inside the game folder, so a session in an
        // environment wrote it into the environment. A rebuild (any profile
        // change) moved the old environment to the trash, script saves
        // included, and the trash keeps only the last few environments: a
        // script mod's progress was lost. A game save itself lives outside the
        // game folder and is not affected.
        let root = fixture();
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        build_environment(&root, "p").fixture("build");
        let saves = environment_root(&root, "p").join("CLEO").join("cleo_saves");
        fs::create_dir_all(&saves).fixture("the game creates the folder");
        fs::write(saves.join("cs0_0.sav"), b"script state").fixture("a script saves");

        rebuild_environment(&root, "p").fixture("rebuild");

        let kept = environment_root(&root, "p").join("CLEO").join("cleo_saves").join("cs0_0.sav");
        assert_eq!(fs::read(&kept).ok().as_deref(), Some(&b"script state"[..]), "the script save is carried over");
        let stash = state_directory(&root).join("tmp");
        let leftovers = collect_files_recursive(&stash).unwrap_or_default();
        assert!(leftovers.is_empty(), "no carried copy is left behind: {leftovers:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[cfg(windows)]
    #[test]
    fn a_folder_the_game_reaches_through_a_junction_is_in_its_environment()
    {
        // Players move a large folder (`audio`, `models`) to another drive and
        // leave a junction in its place. The base walk saw the junction as
        // neither a folder nor a file and skipped it: the environment had none
        // of that folder's files and still verified, so the game started from
        // it without its audio.
        let root = fixture();
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let moved = root.with_extension("moved-audio");
        fs::create_dir_all(moved.join("SFX")).fixture("create the moved folder");
        fs::write(moved.join("SFX").join("GENRL"), b"sound bank").fixture("write a sound bank");
        let junction = |link: &Path, target: &Path| {
            let status = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(target)
                .stdout(std::process::Stdio::null())
                .status()
                .fixture("run mklink");
            assert!(status.success(), "junction {} -> {}", link.display(), target.display());
        };
        junction(&root.join("audio"), &moved);
        // A junction back to the game folder itself must not walk forever.
        junction(&root.join("loop"), &root);

        build_environment(&root, "p").fixture("build");

        let environment = environment_root(&root, "p");
        let copied = environment.join("audio").join("SFX").join("GENRL");
        assert_eq!(fs::read(&copied).ok().as_deref(), Some(&b"sound bank"[..]), "the sound bank is copied");
        let audio = fs::symlink_metadata(environment.join("audio")).fixture("read the copied folder");
        assert!(!audio.file_type().is_symlink(), "a real folder, not a link back to the shared one");
        assert!(!environment.join("loop").exists(), "the junction back to the game folder is not entered");
        // `remove_dir` takes a junction away without touching its target.
        fs::remove_dir(root.join("audio")).fixture("remove the junction");
        fs::remove_dir(root.join("loop")).fixture("remove the loop");
        fs::remove_dir_all(&root).fixture("remove fixture");
        fs::remove_dir_all(&moved).fixture("remove the moved folder");
    }
}
/// The manager's own runtime file, re-rendered by every refresh.
const ENVIRONMENT_INI_KEY: &str = "modloader/modloader.ini";

/// What a refresh makes of a built environment: the `ModLoader` folders it
/// holds that the profile no longer places, which the refreshed ini switches
/// off, and why the environment still needs a rebuild, if it does.
struct RefreshCurrency
{
    ignore_folders: Vec<String>,
    rebuild_reason: Option<String>,
}

impl RefreshCurrency
{
    fn stale(reason: String) -> Self
    {
        return Self {
            ignore_folders: Vec::new(),
            rebuild_reason: Some(reason),
        };
    }
}

/// Whether re-rendering `modloader.ini` makes the environment what a fresh
/// build would make it. Every file the profile places now must already be
/// there, from the same mod and with the same bytes; every other mod file
/// must sit in a `ModLoader` folder no placed file uses, so `IgnoreMods` can
/// switch it off. Patched files and files used in place are built from the
/// game and the patches, so a change to them needs a rebuild.
fn refresh_currency(game_root: &Path, profile_name: &str, manifest: &CowManifest) -> Result<RefreshCurrency, AppError>
{
    if environment_status(game_root, profile_name)?.game_version_changed
    {
        return Ok(RefreshCurrency::stale("the game version changed since the build".to_string()));
    }
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path)?;
    if !crate::planning::parse_profile_patches(&profile.extra)?.is_empty()
    {
        return Ok(RefreshCurrency::stale(
            "the profile patches files, and a build patches them from their sources".to_string(),
        ));
    }
    let plan = collect_run_plan_including_runtime(game_root, profile_name)?;
    let planned = match planned_files(game_root, &plan.placements)
    {
        Ok(planned) => planned,
        Err(reason) => return Ok(RefreshCurrency::stale(reason)),
    };
    let recorded = effective_overlay(&manifest.overlay);
    if let Some(reason) = first_unbuilt_placement(&planned, &recorded)?
    {
        return Ok(RefreshCurrency::stale(reason));
    }
    let ignore_folders = match leftover_modloader_folders(&planned, &recorded)
    {
        Ok(folders) => folders,
        Err(reason) => return Ok(RefreshCurrency::stale(reason)),
    };
    let in_place = InPlaceCheck {
        game_root,
        environment: &environment_root(game_root, profile_name),
        manifest,
        in_place: &plan.in_place,
    };
    if let Some(reason) = changed_in_place_file(&in_place)
    {
        return Ok(RefreshCurrency::stale(reason));
    }
    return Ok(RefreshCurrency {
        ignore_folders,
        rebuild_reason: None,
    });
}

/// One file the profile places, by its game-relative path.
struct PlannedFile<'a>
{
    path: String,
    placement: &'a super::run_plan::RunPlanPlacement,
}

/// The file each game-relative path ends up holding: a later placement to a
/// path overwrites an earlier one, as the build copies them in order.
fn planned_files<'a>(
    game_root: &Path,
    placements: &'a [super::run_plan::RunPlanPlacement],
) -> Result<BTreeMap<String, PlannedFile<'a>>, String>
{
    let mut planned = BTreeMap::new();
    for placement in placements
    {
        let Ok(relative) = placement.destination.strip_prefix(game_root) else {
            return Err(format!(
                "`{}` places {} outside the game folder",
                placement.mod_id,
                placement.destination.display()
            ));
        };
        let path = relative_string(relative);
        planned.insert(entry_key(&path), PlannedFile { path, placement });
    }
    return Ok(planned);
}

/// The manifest's last entry for each path: the file the environment holds.
fn effective_overlay(overlay: &[CowEntry]) -> BTreeMap<String, &CowEntry>
{
    return overlay.iter().map(|entry| (entry_key(&entry.path), entry)).collect();
}

/// The first placed file the environment does not hold as the build would
/// copy it now: missing, from another mod, or with other bytes.
fn first_unbuilt_placement(
    planned: &BTreeMap<String, PlannedFile<'_>>,
    recorded: &BTreeMap<String, &CowEntry>,
) -> Result<Option<String>, AppError>
{
    for (key, file) in planned
    {
        let mod_id = file.placement.mod_id.as_str();
        let built = recorded
            .get(key)
            .filter(|entry| entry.kind == "overlay" && entry.mod_id.as_deref() == Some(mod_id));
        let Some(entry) = built else {
            return Ok(Some(format!("{} from `{mod_id}` is not in the environment", file.path)));
        };
        if !file.placement.source.is_file()
        {
            return Ok(Some(format!("{} from `{mod_id}` lost its source", file.path)));
        }
        let source_hash = sha256_file(&file.placement.source)?;
        if entry.sha256.as_deref() != Some(source_hash.as_str())
        {
            return Ok(Some(format!("{} from `{mod_id}` changed since the build", file.path)));
        }
    }
    return Ok(None);
}

/// The `ModLoader` folders holding mod files the profile no longer places,
/// which `IgnoreMods` switches off. A leftover file anywhere else stays
/// loaded, and one in a folder a placed file also uses cannot be switched
/// off on its own: either needs a rebuild.
fn leftover_modloader_folders(
    planned: &BTreeMap<String, PlannedFile<'_>>,
    recorded: &BTreeMap<String, &CowEntry>,
) -> Result<Vec<String>, String>
{
    let used: BTreeSet<String> = planned
        .values()
        .filter_map(|file| modloader_folder_of(&file.path))
        .map(str::to_lowercase)
        .collect();
    let mut folders: BTreeMap<String, String> = BTreeMap::new();
    let leftovers = recorded
        .iter()
        .filter(|(key, entry)| is_unplaced_mod_file(key, entry, planned));
    for (_, entry) in leftovers
    {
        let owner = entry
            .mod_id
            .as_deref()
            .map_or_else(|| "a patch".to_string(), |id| format!("`{id}`"));
        let Some(folder) = modloader_folder_of(&entry.path).filter(|folder| !folder.starts_with('.')) else {
            return Err(format!(
                "{} from {owner} is no longer placed, and outside a ModLoader mod folder it still loads",
                entry.path
            ));
        };
        if used.contains(&folder.to_lowercase())
        {
            return Err(format!(
                "{} from {owner} is no longer placed, and its folder {folder} holds files the profile places",
                entry.path
            ));
        }
        folders.insert(folder.to_lowercase(), folder.to_string());
    }
    return Ok(folders.into_values().collect());
}

/// The mod folder a game-relative path lies in under `modloader/`, when it
/// is a file inside one.
fn modloader_folder_of(path: &str) -> Option<&str>
{
    let mut parts = path.split(['/', '\\']);
    let first = parts.next()?;
    let folder = parts.next()?;
    let is_inside = first.eq_ignore_ascii_case("modloader") && !folder.is_empty() && parts.next().is_some();
    return is_inside.then_some(folder);
}

/// Whether a file the environment holds is a copy the profile no longer
/// places, rather than the manager's own ini or a file never copied.
fn is_unplaced_mod_file(key: &str, entry: &CowEntry, planned: &BTreeMap<String, PlannedFile<'_>>) -> bool
{
    let is_copied = entry.kind == "overlay" && key != ENVIRONMENT_INI_KEY;
    return is_copied && !planned.contains_key(key);
}

/// The files a profile uses where they lie, and the environment that copied
/// them from the game folder.
struct InPlaceCheck<'a>
{
    game_root: &'a Path,
    environment: &'a Path,
    manifest: &'a CowManifest,
    in_place: &'a [PathBuf],
}

/// The first file used in place whose environment copy no longer matches:
/// edited or added in the game folder since the build, or from a mod the
/// profile no longer uses in place.
fn changed_in_place_file(check: &InPlaceCheck<'_>) -> Option<String>
{
    let built: BTreeSet<String> = check.manifest.base.iter().map(|entry| entry_key(&entry.path)).collect();
    let mut kept = BTreeSet::new();
    for destination in check.in_place
    {
        let Ok(relative) = destination.strip_prefix(check.game_root) else {
            continue;
        };
        let key = base_relative_key(relative);
        let copied = check.environment.join(relative);
        let environment_hash = sha256_file(&copied).ok();
        let is_same = built.contains(&key) && environment_hash.is_some() && environment_hash == sha256_file(destination).ok();
        if !is_same
        {
            return Some(format!("{} changed in the game folder since the build", relative.display()));
        }
        kept.insert(key);
    }
    let dropped = check
        .manifest
        .base
        .iter()
        .find(|entry| is_skipping_base_modloader(Path::new(&entry.path)) && !kept.contains(&entry_key(&entry.path)));
    return dropped.map(|entry| format!("{} is from a mod the profile no longer uses in place", entry.path));
}
/// The player's data a rebuild carries from the old environment into the new
/// one: copied aside before the old environment goes to the trash, put into
/// the new one once it is built. The copy is removed however the rebuild ends;
/// the old environment, data included, stays restorable from the trash.
struct CarriedUserData
{
    stash: Option<PathBuf>,
}

impl Drop for CarriedUserData
{
    fn drop(&mut self)
    {
        if let Some(stash) = &self.stash
        {
            let _ = fs::remove_dir_all(stash);
        }
    }
}

/// Copy aside the player's data the game wrote into the environment: the
/// adapter's game-tree user-data folders (San Andreas: CLEO's script saves).
fn stash_environment_user_data(game_root: &Path, profile_name: &str) -> Result<CarriedUserData, AppError>
{
    let mut carried = CarriedUserData { stash: None };
    let root = environment_root(game_root, profile_name);
    let folders = discover_install_at(game_root).map_or(&[][..], |install| install.adapter.game_tree_user_data_folders());
    let stash = state_directory(game_root).join("tmp").join(format!(
        "environment-user-data-{}-{}-{}",
        safe_name(profile_name),
        std::process::id(),
        unix_now()
    ));
    for folder in folders.iter().filter(|folder| root.join(folder).is_dir())
    {
        carried.stash = Some(stash.clone());
        for file in collect_files_recursive(&root.join(folder))?
        {
            let Ok(relative) = file.strip_prefix(&root) else {
                continue;
            };
            let copy = stash.join(relative);
            if let Some(parent) = copy.parent()
            {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&file, &copy).with_context(|| format!("keep {}", file.display()))?;
        }
    }
    return Ok(carried);
}

/// Put the carried data into the rebuilt environment. A file the new build
/// placed itself (a mod shipping that path) keeps the build's bytes.
fn restore_environment_user_data(game_root: &Path, profile_name: &str, carried: &CarriedUserData) -> Result<(), AppError>
{
    let Some(stash) = &carried.stash else {
        return Ok(());
    };
    let root = environment_root(game_root, profile_name);
    for file in collect_files_recursive(stash)?
    {
        let Ok(relative) = file.strip_prefix(stash) else {
            continue;
        };
        let destination = root.join(relative);
        if destination.exists()
        {
            continue;
        }
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&file, &destination).with_context(|| format!("carry {}", destination.display()))?;
    }
    return Ok(());
}
