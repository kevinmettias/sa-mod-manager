use crate::prelude::*;

/// A launched game is waited on for one minute; error logs quote the last
/// 1500 characters; a fingerprint name uses 16 leading hash characters.
const PROCESS_WAIT_MS: u32 = 60_000;
const LOG_TAIL_CHARS: usize = 1500;
const FINGERPRINT_PREFIX_BYTES: usize = 16;
#[cfg(test)]
const SAMPLE_SEGMENT_LEN: usize = 16;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsProbeReport
{
    pub(crate) provider: String,
    pub(crate) mount_ok: bool,
    pub(crate) launch_pid: u32,
    pub(crate) exit_code: u32,
    pub(crate) virtual_read_ok: bool,
    /// A 32-bit child sees the same virtual mount (needs the x86 USVFS
    /// components for 32-bit games).
    pub(crate) virtual_read_32bit: bool,
    pub(crate) write_isolation_ok: bool,
    pub(crate) provider_log: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) detail: Option<String>,
}

#[cfg(windows)]
/// The provider, mount handle and paths one 32-bit probe uses.
struct X86Probe<'a>
{
    api: &'a super::vfs_provider::api::VfsProviderApi,
    handle: *mut std::ffi::c_void,
    wow: &'a Path,
    fake_game: &'a Path,
    overwrite: &'a Path,
}

/// The 32-bit child probe's verdict and, when it failed, why.
struct ProbeOutcome
{
    mounted: bool,
    detail: Option<String>,
}

/// End-to-end proof that a provider actually mounts and injects: a harmless
/// `cmd.exe` reads a file that exists only in a virtual directory. The real
/// game is not started and the game root is a disposable directory.
#[cfg(windows)]
pub(crate) fn probe_vfs_provider(
    game_root: &Path,
) -> Result<VfsProbeReport, AppError>
{
    let api = super::vfs_provider::api::open()?;
    const CAP_MOUNT: u32 = 1 << 0;
    const CAP_LAUNCH: u32 = 1 << 1;
    if api.capabilities & (CAP_MOUNT | CAP_LAUNCH) != (CAP_MOUNT | CAP_LAUNCH)
    {
        return Err(AppError::Usage(
            "the VFS provider does not report mount and launch capabilities".to_string(),
        ));
    }
    let unique = format!("vfs-probe-{}-{}", std::process::id(), unix_now());
    let log_path = state_directory(game_root)
        .join("logs")
        .join(format!("vfs-probe-{}-{}.log", std::process::id(), unix_now()));
    if let Some(parent) = log_path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let root = state_directory(game_root).join("tmp").join(unique);
    let fake_game = root.join("game");
    let source = root.join("source");
    let overwrite = root.join("overwrite");
    fs::create_dir_all(&fake_game)?;
    fs::create_dir_all(&source)?;
    fs::create_dir_all(&overwrite)?;
    fs::write(source.join("virtual.txt"), b"virtual-content\n")?;
    fs::write(source.join("virtual32.txt"), b"virtual-content-32\n")?;

    let handle = match api.create(&fake_game, Some(&log_path))
    {
        Ok(handle) => handle,
        Err(err) =>
        {
            let _ = fs::remove_dir_all(&root);
            return Err(err);
        }
    };
    let result = (|| -> Result<VfsProbeReport, AppError> {
        api.mount(handle, &source, "mods", 0)?;
        // The overwrite mount is last and redirects writes under the game root
        // to a manager-controlled directory.
        api.mount(
            handle,
            &overwrite,
            "",
            super::vfs_provider::VFS_MOUNT_CREATE_TARGET,
        )?;
        let comspec = env::var_os("COMSPEC")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows\\System32\\cmd.exe"));
        let pid = api.launch(
            handle,
            &comspec,
            Some(
                "/c type mods\\virtual.txt > probe-result.txt & echo changed > mods\\virtual.txt",
            ),
            &fake_game,
        )?;
        let exit_code = wait_for_process(pid, PROCESS_WAIT_MS)?;
        // New files are redirected by the create-target mount, so the output
        // may be in the overwrite directory rather than the game root.
        let overwrite_result = overwrite.join("probe-result.txt");
        let base_result = fake_game.join("probe-result.txt");
        let output = fs::read_to_string(&overwrite_result)
            .or_else(|_| fs::read_to_string(&base_result))
            .unwrap_or_default();
        let virtual_read_ok = output.contains("virtual-content");
        // 32-bit games need the x86 USVFS components; a 32-bit child is the
        // quickest way to tell whether they are installed.
        let wow = PathBuf::from("C:\\Windows\\SysWOW64\\cmd.exe");
        let probe = probe_32bit_mount(X86Probe {
            api: &api,
            handle,
            wow: &wow,
            fake_game: &fake_game,
            overwrite: &overwrite,
        });
        let virtual_read_32bit = probe.mounted;
        let x86_detail = probe.detail;
        let source_after = fs::read_to_string(source.join("virtual.txt"))
            .unwrap_or_default();
        let redirected =
            fs::read_to_string(overwrite.join("mods").join("virtual.txt"))
                .unwrap_or_default();
        let write_isolation_ok =
            source_after.contains("virtual-content") && redirected.contains("changed");
        let mut details = Vec::new();
        if !virtual_read_ok
        {
            details.push(format!(
                "the virtual file was not visible (cmd exit {exit_code}); checked {} and {}",
                overwrite_result.display(),
                base_result.display()
            ));
        }
        else if overwrite_result.is_file()
        {
            details.push(format!(
                "new output file was redirected to {}",
                overwrite_result.display()
            ));
        }
        if !write_isolation_ok
        {
            details.push(format!(
                "existing mod-source writes are not isolated: source now '{}', overwrite copy '{}'",
                source_after.trim(),
                redirected.trim()
            ));
        }
        if let Some(detail) = x86_detail
        {
            details.push(detail);
        }
        if !virtual_read_32bit
        {
            if let Ok(text) = fs::read_to_string(&log_path)
            {
                let tail: String = text
                    .chars()
                    .skip(text.chars().count().saturating_sub(LOG_TAIL_CHARS))
                    .collect();
                if !tail.trim().is_empty()
                {
                    details.push(format!("provider log tail: {}", tail.trim()));
                }
            }
        }
        return Ok(VfsProbeReport {
            provider: api.path.clone(),
            mount_ok: true,
            launch_pid: pid,
            exit_code,
            virtual_read_ok,
            virtual_read_32bit,
            write_isolation_ok,
            provider_log: log_path.display().to_string(),
            detail: if details.is_empty()
            {
                None
            }
            else
            {
                Some(details.join("; "))
            },
        });
    })();
    api.destroy(handle);
    let _ = fs::remove_dir_all(&root);
    return result;
}

/// Run the 32-bit child probe; returns whether it read the virtual file and a
/// failure detail when it did not.
fn probe_32bit_mount(probe: X86Probe<'_>) -> ProbeOutcome
{
    let X86Probe {
        api,
        handle,
        wow,
        fake_game,
        overwrite,
    } = probe;
    if !wow.is_file()
    {
        return ProbeOutcome {
            mounted: false,
            detail: Some("C:\\Windows\\SysWOW64\\cmd.exe was not found".to_string()),
        };
    }
    let pid = match api.launch(
        handle,
        wow,
        Some("/c type mods\\virtual32.txt > probe-result-32.txt"),
        fake_game,
    )
    {
        Ok(pid) => pid,
        Err(err) =>
        {
            return ProbeOutcome {
                mounted: false,
                detail: Some(format!("the 32-bit child could not launch: {err}")),
            };
        }
    };
    let code = match wait_for_process(pid, PROCESS_WAIT_MS)
    {
        Ok(code) => code,
        Err(err) =>
        {
            return ProbeOutcome {
                mounted: false,
                detail: Some(format!("the 32-bit child did not exit: {err}")),
            };
        }
    };
    let overwrite_output = overwrite.join("probe-result-32.txt");
    let base_output = fake_game.join("probe-result-32.txt");
    let output = fs::read_to_string(&overwrite_output)
        .or_else(|_| fs::read_to_string(&base_output))
        .unwrap_or_default();
    if output.contains("virtual-content-32")
    {
        return ProbeOutcome { mounted: true, detail: None };
    }
    return ProbeOutcome {
        mounted: false,
        detail: Some(format!(
            "the 32-bit child did not see the virtual mount (exit {code}); \
             overwrite output exists={}, base output exists={}, content={:?}",
            overwrite_output.is_file(),
            base_output.is_file(),
            output.trim()
        )),
    };
}

#[cfg(windows)]
fn safe_relative(target: &str) -> bool
{
    let path = Path::new(target);
    return !path.is_absolute()
        && !path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir));
}

#[cfg(windows)]
#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsLaunchReport
{
    pub(crate) provider: String,
    pub(crate) profile: String,
    pub(crate) pid: u32,
    pub(crate) exit_code: u32,
    pub(crate) directory_mounts: usize,
    pub(crate) file_overlays: usize,
    pub(crate) overwrite_root: String,
    pub(crate) write_isolation_supported: bool,
    pub(crate) provider_log: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) managed_save_revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) live_restored: Option<bool>,
    /// Library sources or file overlays that changed during the session.
    pub(crate) drift: Vec<String>,
    pub(crate) notes: Vec<String>,
}

#[cfg(windows)]
struct VfsLaunchCore
{
    pid: u32,
    exit_code: u32,
    managed_save_revision: Option<String>,
    live_restored: Option<bool>,
}

/// Per-run save-set precedence: an unmanaged launch has none, an explicit
/// selection wins, otherwise the profile binding applies (and the caller may
/// then create the default vault).
#[cfg(windows)]
fn pick_save_set(
    saves: SaveManagement,
    requested: Option<&str>,
    bound: Option<String>,
) -> Option<String>
{
    if !saves.is_managed()
    {
        return None;
    }
    if let Some(name) = requested
    {
        return Some(name.to_string());
    }
    return bound;
}

/// Whether a launch manages save sets at all.
#[derive(Clone, Copy)]
enum SaveManagement
{
    Managed,
    Unmanaged,
}

impl SaveManagement
{
    fn is_managed(self) -> bool
    {
        return matches!(self, SaveManagement::Managed);
    }
}

/// The per-profile create-target (overwrite) root. It must live outside the
/// game root: a create-target mount whose source sits under a virtualized
/// directory is itself virtualized again, so new files redirect into their own
/// subtree instead of reaching disk (observed with ModLoader's log file). The
/// overwrite is manager cache, not game data, so it belongs beside the manager
/// configuration.
#[cfg(windows)]
fn vfs_overwrite_root(game_root: &Path, profile_name: &str) -> PathBuf
{
    let canonical = normalize_path(&game_root.display().to_string());
    let fingerprint =
        super::content_identity::sha256_bytes(canonical.to_ascii_lowercase().as_bytes());
    // `sha256_bytes` returns `sha256:<hex>`; the prefix cannot be a path segment.
    let fingerprint = fingerprint.strip_prefix("sha256:").unwrap_or(&fingerprint);
    let base = crate::settings::manager_config_directory()
        .unwrap_or_else(std::env::temp_dir);
    return base
        .join("vfs-overwrite")
        .join(&fingerprint[..FINGERPRINT_PREFIX_BYTES])
        .join(safe_name(profile_name));
}

#[cfg(windows)]
fn save_roots_for_profile(
    game_root: &Path,
    profile_name: &str,
) -> Option<Vec<(String, PathBuf)>>
{
    let policy = resolve_save_policy(
        game_root,
        profile_name,
        &SavePolicyOverrides::default(),
    );
    let root = policy
        .save_root
        .clone()
        .or_else(|| discover_save_root_for_adapter(policy.adapter, None).ok())?;
    return Some(vec![("saves".to_string(), root)]);
}

fn wait_for_process(pid: u32, timeout_ms: u32) -> Result<u32, AppError>
{
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, millis: u32) -> u32;
        fn GetExitCodeProcess(handle: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x0000_1000;
    // SAFETY: pid names the process the caller launched; OpenProcess validates the access mask and returns null on failure, which is checked before use.
    let handle = unsafe {
        OpenProcess(
            SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if handle.is_null()
    {
        return Err(AppError::Tool(format!(
            "could not open the launched process {pid}: {}",
            std::io::Error::last_os_error()
        )));
    }
    // SAFETY: handle is the non-null process handle opened above and owned here; waiting does not free or alias it.
    let waited = unsafe { WaitForSingleObject(handle, timeout_ms) };
    if waited != 0
    {
        // SAFETY: handle is the non-null handle owned only by this scope and is closed exactly once before the error return.
        unsafe
        {
            CloseHandle(handle);
        }
        return Err(AppError::Tool(format!(
            "the launched process {pid} did not exit (wait result {waited})"
        )));
    }
    let mut exit_code = 0u32;
    // SAFETY: handle is still the open handle owned by this scope; `exit_code` is a live u32 out-parameter.
    let read = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
    // SAFETY: handle is the non-null handle owned only by this scope and is closed exactly once before returning.
    unsafe
    {
        CloseHandle(handle);
    }
    if read == 0
    {
        return Err(AppError::Tool(
            "could not read the launched process exit code".to_string(),
        ));
    }
    return Ok(exit_code);
}
