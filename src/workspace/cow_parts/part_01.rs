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
