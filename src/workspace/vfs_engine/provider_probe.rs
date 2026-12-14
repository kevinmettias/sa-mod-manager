//! End-to-end probe that a VFS provider mounts, injects and isolates writes, including the 32-bit child probe.

use super::{Serialize, Path, AppError, CAP_MOUNT, CAP_LAUNCH, unix_now, state_directory, fs, env, PathBuf, wait_for_process};

/// A launched game is waited on for one minute.
pub(super) const PROCESS_WAIT_MS: u32 = 60_000;

/// Error logs quote the last 1500 characters.
pub(super) const LOG_TAIL_CHARS: usize = 1500;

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
pub(super) struct X86Probe<'a>
{
    pub(super) api: &'a super::super::vfs_provider::api::VfsProviderApi,
    pub(super) handle: *mut std::ffi::c_void,
    pub(super) wow: &'a Path,
    pub(super) fake_game: &'a Path,
    pub(super) overwrite: &'a Path,
}

/// The 32-bit child probe's verdict and, when it failed, why.
pub(super) struct ProbeOutcome
{
    pub(super) mounted: bool,
    pub(super) detail: Option<String>,
}

/// End-to-end proof that a provider actually mounts and injects: a harmless
/// `cmd.exe` reads a file that exists only in a virtual directory. The real
/// game is not started and the game root is a disposable directory.
#[cfg(windows)]
pub(crate) fn probe_vfs_provider(
    game_root: &Path,
) -> Result<VfsProbeReport, AppError>
{
    let api = super::super::vfs_provider::api::open()?;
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
            super::super::vfs_provider::VFS_MOUNT_CREATE_TARGET,
        )?;
        let comspec = env::var_os("COMSPEC")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows\\System32\\cmd.exe"));
        let pid = api.launch_from_arguments(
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
pub(super) fn probe_32bit_mount(probe: X86Probe<'_>) -> ProbeOutcome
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
    let pid = match api.launch_from_arguments(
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

#[cfg(not(windows))]
pub(crate) fn probe_vfs_provider(
    _game_root: &Path,
) -> Result<VfsProbeReport, AppError>
{
    return Err(AppError::Usage(
        "the VFS provider is Windows-only".to_string(),
    ));
}
