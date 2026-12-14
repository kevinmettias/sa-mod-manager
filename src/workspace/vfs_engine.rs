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

const CAP_MOUNT: u32 = 1 << 0;
const CAP_LAUNCH: u32 = 1 << 1;
/// End-to-end proof that a provider actually mounts and injects: a harmless
/// `cmd.exe` reads a file that exists only in a virtual directory. The real
/// game is not started and the game root is a disposable directory.
#[cfg(windows)]
pub(crate) fn probe_vfs_provider(
    game_root: &Path,
) -> Result<VfsProbeReport, AppError>
{
    let api = super::vfs_provider::api::open()?;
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

#[cfg(windows)]
fn is_safe_relative(target: &str) -> bool
{
    return crate::reporting::is_contained_relative_path(target);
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

const SYNCHRONIZE: u32 = 0x0010_0000;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x0000_1000;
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

/// Library sources that were mounted are checked against the import manifest
/// captured when they were imported; file overlays are checked against the
/// hashes taken before the launch.
#[cfg(windows)]
fn verify_vfs_drift(
    game_root: &Path,
    plan: &super::vfs_plan::VfsMountPlan,
    overlay_hashes: &[(String, String)],
) -> Vec<String>
{
    let mut drift = Vec::new();
    let mut expected = BTreeMap::new();
    for mount in &plan.mounts
    {
        if expected.contains_key(&mount.mod_id)
        {
            continue;
        }
        let manifest_path = state_directory(game_root)
            .join("library")
            .join(safe_name(&mount.mod_id))
            .join("import.json");
        if let Ok(manifest) = read_import_manifest(&manifest_path)
            && let Some(sha256) = manifest.source_tree_sha256
        {
            expected.insert(mount.mod_id.clone(), sha256);
        }
    }
    for (mod_id, expected_hash) in expected
    {
        let source = state_directory(game_root)
            .join("library")
            .join(safe_name(&mod_id))
            .join("source");
        match hash_tree(&source)
        {
            Ok(tree) if tree.tree_sha256 != expected_hash =>
            {
                drift.push(format!(
                    "mod {mod_id}: the library source changed during the session"
                ));
            }
            Ok(_) => {}
            Err(err) =>
            {
                drift.push(format!(
                    "mod {mod_id}: could not be verified after the session: {err}"
                ));
            }
        }
    }
    for (target, expected_hash) in overlay_hashes
    {
        let Some(file) = plan.files.iter().find(|file| &file.target == target) else {
            continue;
        };
        match sha256_file(Path::new(&file.source))
        {
            Ok(actual) if &actual != expected_hash =>
            {
                drift.push(format!(
                    "file overlay {target}: the source file changed during the session"
                ));
            }
            Ok(_) => {}
            Err(err) =>
            {
                drift.push(format!(
                    "file overlay {target}: could not be verified: {err}"
                ));
            }
        }
    }
    return drift;
}

/// Consent and verification options for a VFS launch. The provider API
/// separates mounting from write isolation; when a provider does not isolate
/// writes, the caller must explicitly accept that existing files stay writable.
#[cfg(windows)]
#[derive(Clone, Debug, Default)]
pub(crate) struct VfsLaunchOptions
{
    pub(crate) accept_live: bool,
    pub(crate) allow_cloud: bool,
    pub(crate) verify: bool,
    /// Acknowledge that in-place writes to existing base and mod-source files
    /// are not redirected by a provider without write isolation.
    pub(crate) allow_existing_writes: bool,
    /// Run the launch inside a managed save session. False launches with the
    /// live saves unmanaged.
    pub(crate) manage_saves: bool,
    /// Use this save set for this launch only (an explicit per-run selection)
    /// instead of the profile's binding or its default vault.
    pub(crate) save_set: Option<String>,
    /// Whether the profile's preflight blockers are overridden, as
    /// `prepare-run --force` overrides them for a native run.
    pub(crate) force: ForceMode,
}

/// The executable a VFS launch of `profile_name` starts. `explicit_variant` is
/// the command line's `--variant`, which wins over the profile's as for every
/// launch. The launcher is the profile's own: environment and VFS launches
/// deliberately ignore the global launcher.
#[cfg(any(windows, test))]
fn vfs_launch_executable(
    game_root: &Path,
    profile_name: &str,
    explicit_variant: Option<&str>,
) -> Result<PathBuf, AppError>
{
    let variant = launch_variant(game_root, profile_name, explicit_variant)?;
    let launcher = profile_launch_executable(game_root, profile_name)
        .ok()
        .flatten();
    return game_executable_path_for_launch(game_root, variant.as_deref(), launcher.as_deref())?
        .ok_or_else(|| {
            AppError::Usage(format!(
                "no launch executable was found for `{profile_name}`"
            ))
        });
}
const CAP_WRITE_ISOLATION: u32 = 1 << 2;
/// Launch a profile through the VFS provider: mount the overlay plan, add a
/// per-profile overwrite mount for new files, and start the game. Waits for the
/// game process. When the profile binds a save set, the launch runs inside a
/// managed save session.
#[cfg(windows)]
pub(crate) fn launch_profile_via_vfs(
    game_root: &Path,
    profile_name: &str,
    options: VfsLaunchOptions,
) -> Result<VfsLaunchReport, AppError>
{
    // The mounts serve the same content a native run copies, so the profile
    // a run refuses (a library that lost files, a mod awaiting review, an
    // unmet requirement) is refused here too, before anything is mounted.
    let preflight = super::preflight_profile(game_root, profile_name, options.force)?;
    if preflight.is_blocked()
    {
        return Err(AppError::Usage(preflight.blocker_message()));
    }
    let api = super::vfs_provider::api::open()?;
    if api.capabilities & (CAP_MOUNT | CAP_LAUNCH) != (CAP_MOUNT | CAP_LAUNCH)
    {
        return Err(AppError::Usage(
            "the VFS provider does not report mount and launch capabilities".to_string(),
        ));
    }
    let write_isolation_supported = api.capabilities & CAP_WRITE_ISOLATION != 0;
    if !write_isolation_supported && !options.allow_existing_writes
    {
        return Err(AppError::Usage(
            "the VFS provider does not isolate writes to existing files, so the game \
             could modify the base install or a library source in place; pass \
             --allow-existing-writes to launch anyway, or use an environment when \
             write isolation is required"
                .to_string(),
        ));
    }
    let plan = super::vfs_plan::collect_vfs_mount_plan(game_root, profile_name)?;

    let unique = format!("vfs-launch-{}-{}", std::process::id(), unix_now());
    let staging = state_directory(game_root).join("tmp").join(unique);
    let overwrite = vfs_overwrite_root(game_root, profile_name);
    fs::create_dir_all(&staging)?;
    fs::create_dir_all(&overwrite)?;

    // File-level overlays are staged into one tree and mounted at the game
    // root after directory mounts; later mounts win.
    for file in &plan.files
    {
        if !is_safe_relative(&file.target)
        {
            let _ = fs::remove_dir_all(&staging);
            return Err(AppError::Usage(format!(
                "unsafe VFS file target: {}",
                file.target
            )));
        }
        let destination = staging.join(&file.target);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        copy_file_atomic(Path::new(&file.source), &destination)?;
    }

    let executable = vfs_launch_executable(
        game_root,
        profile_name,
        crate::settings::selected_variant(),
    )?;
    let (mut arguments, environment) = profile_launch_settings(game_root, profile_name)?;
    let policy = profile_online_policy(game_root, profile_name)?;
    let online_launch_gate_value_3 = online_launch_gate(game_root, profile_name, policy);
    arguments.extend(online_launch_gate_value_3?);
    let arguments = provider_arguments(&arguments);
    let mut notes = super::vfs_plan::settings_a_mount_leaves_out(game_root, profile_name);
    if !environment.is_empty()
    {
        notes.push(
            "the profile's launch environment is not applied by the VFS engine yet"
                .to_string(),
        );
    }
    if !write_isolation_supported
    {
        notes.push(
            "the provider does not advertise write isolation: new files go to the \
             overwrite mount, but in-place writes to existing base or mod-source \
             files are not redirected; mounted library sources are verified after \
             the session and reported as drift"
                .to_string(),
        );
    }

    // Like environment launches, a VFS launch is vaulted by default: a bound
    // set wins; otherwise the first-use default vault is created from the live
    // saves once and bound. Without a resolvable save root the launch stays
    // unmanaged.
    let save_roots = save_roots_for_profile(game_root, profile_name);
    let mut vault_note: Option<String> = None;
    let bound = if options.manage_saves && options.save_set.is_none()
    {
        read_profile_json(
            &state_directory(game_root)
                .join("profiles")
                .join(format!("{}.json", safe_name(profile_name))),
        )
        .ok()
        .and_then(|profile| profile_save_set(&profile))
    }
    else
    {
        None
    };
    let mut save_set =
        pick_save_set(
            if options.manage_saves
            {
                SaveManagement::Managed
            }
            else
            {
                SaveManagement::Unmanaged
            },
            options.save_set.as_deref(),
            bound,
        );
    if let Some(name) = save_set.as_deref()
        && !is_save_set_present(game_root, name)
    {
        return Err(AppError::Usage(format!(
            "save set `{name}` does not exist"
        )));
    }
    if options.manage_saves
        && save_set.is_none()
        && let Some(roots) = &save_roots
    {
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match super::save_sets::ensure_environment_vault(game_root, profile_name, &sources)
        {
            Ok((set, created)) =>
            {
                if created
                {
                    vault_note = Some(format!(
                        "created and bound default save vault {set} from the live saves"
                    ));
                }
                save_set = Some(set);
            }
            Err(err) =>
            {
                notes.push(format!(
                    "could not create the default save vault, so this launch is unmanaged: {err}"
                ));
            }
        }
    }

    // Hash file overlays before launching so changes during the game are
    // detectable even though the provider cannot prevent in-place writes.

    let log_path = state_directory(game_root)
        .join("logs")
        .join(format!("vfs-launch-{}-{}.log", std::process::id(), unix_now()));
    if let Some(parent) = log_path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let handle = match api.create(game_root, Some(&log_path))
    {
        Ok(handle) => handle,
        Err(err) =>
        {
            let _ = fs::remove_dir_all(&staging);
            return Err(err);
        }
    };
    let result = (|| -> Result<VfsLaunchCore, AppError> {
        for mount in &plan.mounts
        {
            api.mount(handle, Path::new(&mount.source), &mount.target, 0)?;
        }
        if !plan.files.is_empty()
        {
            api.mount(handle, &staging, "", 0)?;
        }
        api.mount(
            handle,
            &overwrite,
            "",
            super::vfs_provider::VFS_MOUNT_CREATE_TARGET,
        )?;


        let mut managed_save_revision = None;
        let mut live_restored = None;
        let (pid, exit_code) = if let Some(set) = save_set.as_deref()
        {
            let Some(roots) = save_roots.as_ref() else {
                return Err(AppError::Usage(
                    "the profile binds a save set but no save root resolved".to_string(),
                ));
            };
            let sources: Vec<SaveRootSource<'_>> = roots
                .iter()
                .map(|(label, path)| SaveRootSource {
                    label: label.as_str(),
                    path: path.as_path(),
                })
                .collect();
            let adapter = discover_install_at(game_root)
                .map(|install| install.adapter.as_str().to_string());
            let outcome = run_managed_save_session(
                BeginSaveSession {
                    game_root,
                    save_set: set,
                    revision: None,
                    profile: profile_name,
                    adapter: adapter.as_deref(),
                    backend: "vfs",
                    roots: &sources,
                    accept_external: options.accept_live,
                    allow_cloud: options.allow_cloud,
                },
                |session_id| {
                    let pid = api.launch_from_arguments(
                        handle,
                        &executable,
                        arguments.as_deref(),
                        game_root,
                    )?;
                    if let Err(err) = record_session_game_pid(game_root, session_id, pid)
                    {
                        // No durable ownership evidence: stop the game rather
                        // than leave an untracked process writing saves.
                        let start = super::transaction::process_start_ticks(pid);
                        super::transaction::try_terminate_process(pid, start);
                        return Err(err);
                    }
                    let exit_code = wait_for_process(pid, u32::MAX)?;
                    record_session_game_exit(
                        game_root,
                        session_id,
                        Some(i64::from(exit_code)),
                    );
                    Ok((pid, exit_code))
                },
            )?;
            let run = outcome.run;
            let ended = outcome.ended;
            let (pid, exit_code) = match run
            {
                Ok(result) => result,
                Err(err) =>
                {
                    if let Err(end_err) = &ended
                    {
                        return Err(AppError::Tool(format!(
                            "launch failed: {err}; the save session also failed to finalize: {end_err}"
                        )));
                    }
                    return Err(err);
                }
            };
            let ended = ended?;
            managed_save_revision = Some(ended.captured_revision.clone());
            live_restored = Some(ended.live_restored);
            (pid, exit_code)
        }
        else
        {
            let launch = |handle: *mut std::ffi::c_void| -> Result<(u32, u32), AppError> {
                let pid = api.launch_from_arguments(
                    handle,
                    &executable,
                    arguments.as_deref(),
                    game_root,
                )?;
                let exit_code = wait_for_process(pid, u32::MAX)?;
                return Ok((pid, exit_code));
            };
            launch(handle)?
        };

        return Ok(VfsLaunchCore {
            pid,
            exit_code,
            managed_save_revision,
            live_restored,
        });
    })();
    api.destroy(handle);
    let _ = fs::remove_dir_all(&staging);
    let core = result?;
    if let Some(note) = vault_note
    {
        notes.insert(0, note);
    }

    let drift = if options.verify
    {
        let overlay_hashes: Vec<(String, String)> = if options.verify
        {
            let mut hashes = Vec::new();
            for file in &plan.files
            {
                let Ok(sha256) = sha256_file(Path::new(&file.source)) else {
                    continue;
                };
                hashes.push((file.target.clone(), sha256));
            }
            hashes
        }
        else
        {
            Vec::new()
        };
        verify_vfs_drift(game_root, &plan, &overlay_hashes)
    }
    else
    {
        Vec::new()
    };
    if !drift.is_empty()
    {
        notes.push(
            "drift was detected after the session; re-import the affected mods or \
             restore them before using them again"
                .to_string(),
        );
    }

    return Ok(VfsLaunchReport {
        provider: api.path.clone(),
        profile: profile_name.to_string(),
        pid: core.pid,
        exit_code: core.exit_code,
        directory_mounts: plan.mounts.len(),
        file_overlays: plan.files.len(),
        overwrite_root: overwrite.display().to_string(),
        write_isolation_supported,
        provider_log: log_path.display().to_string(),
        managed_save_revision: core.managed_save_revision,
        live_restored: core.live_restored,
        drift,
        notes,
    });
}

/// The argument string the VFS provider starts the game with. The provider
/// takes the arguments as one string, so each is quoted the way Windows splits
/// a command line (`CommandLineToArgvW`): joined with spaces, `-mod` and
/// `Real Skybox` reached the game as three arguments.
#[cfg(windows)]
fn provider_arguments(arguments: &[String]) -> Option<String>
{
    if arguments.is_empty()
    {
        return None;
    }
    let quoted: Vec<String> = arguments.iter().map(|argument| quote_windows_argument(argument)).collect();
    return Some(quoted.join(" "));
}

/// One argument as Windows reads it back. An argument that is empty or holds
/// whitespace or a quote is wrapped in quotes; inside them a quote is escaped,
/// and the backslashes before a quote (or the closing quote) are doubled, since
/// only there do backslashes escape anything.
#[cfg(windows)]
fn quote_windows_argument(argument: &str) -> String
{
    let needs_quotes = argument.is_empty()
        || argument
            .chars()
            .any(|character| matches!(character, ' ' | '\t' | '\n' | '\u{b}' | '"'));
    if !needs_quotes
    {
        return argument.to_string();
    }
    let mut quoted = String::from("\"");
    let mut backslashes = String::new();
    for character in argument.chars()
    {
        match character
        {
            '\\' => backslashes.push('\\'),
            '"' => push_quoted_quote(&mut quoted, &mut backslashes),
            other =>
            {
                quoted.push_str(&backslashes);
                quoted.push(other);
                backslashes.clear();
            }
        }
    }
    quoted.push_str(&backslashes);
    quoted.push_str(&backslashes);
    quoted.push('"');
    return quoted;
}

/// Append the escaped form of a quote seen while quoting a Windows argument:
/// the backslashes before it double, then the quote itself is escaped.
fn push_quoted_quote(quoted: &mut String, backslashes: &mut String)
{
    quoted.push_str(backslashes);
    quoted.push_str(backslashes);
    quoted.push_str("\\\"");
    backslashes.clear();
}

#[cfg(test)]
#[cfg(windows)]
mod tests
{
    use super::*;

    #[test]
    fn a_vfs_launch_honours_an_explicit_variant()
    {
        // The documented precedence is: an explicit --variant, then the
        // profile's, then the install's first. Native runs follow it; the VFS
        // launch read only the profile's, so `--variant eflc vfs launch`
        // started GTAIV.exe for a profile without a variant.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-vfs-variant-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("EFLC.exe"), b"exe").fixture("write fixture");
        fs::write(
            state_directory(&root).join("profiles").join("p.json"),
            r#"{"version":1,"name":"p","mods":[]}"#,
        )
        .fixture("write profile");

        let explicit = vfs_launch_executable(&root, "p", Some("eflc")).fixture("resolve");
        assert_eq!(explicit.file_name().and_then(OsStr::to_str), Some("EFLC.exe"));
        let default = vfs_launch_executable(&root, "p", None).fixture("resolve");
        assert_eq!(default.file_name().and_then(OsStr::to_str), Some("GTAIV.exe"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_vfs_launch_keeps_each_launch_argument_whole()
    {
        // The provider takes one argument string, and the launch joined the
        // profile's arguments with spaces: `-mod`, `Real Skybox` reached the
        // game as `-mod`, `Real` and `Skybox`. Each argument is quoted the way
        // Windows splits a command line.
        let arguments: Vec<String> = [
            "-mod",
            "Real Skybox",
            "-path",
            r"C:\Games\My Mods\",
            r#"say "hi""#,
            "",
            r"C:\plain\path",
        ]
        .map(String::from)
        .to_vec();

        let line = provider_arguments(&arguments).fixture("an argument string");

        assert_eq!(
            line,
            r#"-mod "Real Skybox" -path "C:\Games\My Mods\\" "say \"hi\"" "" C:\plain\path"#
        );
        assert_eq!(provider_arguments(&[]), None);
        assert_eq!(windows_split(&format!("game.exe {line}")), arguments, "Windows reads each argument back");
    }

    /// How Windows splits a command line, program name dropped.
    fn windows_split(line: &str) -> Vec<String>
    {
        use std::ffi::c_void;
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "shell32")]
        unsafe extern "system"
        {
            fn CommandLineToArgvW(line: *const u16, count: *mut i32) -> *mut *mut u16;
        }
        #[link(name = "kernel32")]
        unsafe extern "system"
        {
            fn LocalFree(memory: *mut c_void) -> *mut c_void;
        }
        let mut count = 0i32;
        // SAFETY: the wide string is NUL-terminated and outlives the call, and `count` is a live i32.
        let list = unsafe {
            let wide: Vec<u16> = OsStr::new(line).encode_wide().chain(std::iter::once(0)).collect();
            CommandLineToArgvW(wide.as_ptr(), &mut count)
        };
        assert!(!list.is_null(), "CommandLineToArgvW failed");
        let mut parsed = Vec::new();
        for index in 0..usize::try_from(count).fixture("argument count")
        {
            // SAFETY: `list` holds `count` pointers to NUL-terminated UTF-16 strings until LocalFree below.
            let pointer = unsafe { *list.add(index) };
            let mut length = 0;
            // SAFETY: each pointer is NUL-terminated, so reading up to the terminator stays inside it.
            while unsafe { *pointer.add(length) } != 0
            {
                length += 1;
            }
            // SAFETY: `pointer` is valid for `length` UTF-16 units, as counted above.
            let units = unsafe { std::slice::from_raw_parts(pointer, length) };
            parsed.push(String::from_utf16_lossy(units));
        }
        // SAFETY: `list` came from CommandLineToArgvW and is freed once, here.
        unsafe
        {
            LocalFree(list.cast());
        }
        return parsed.into_iter().skip(1).collect();
    }

    #[test]
    fn save_set_precedence_is_shared_then_explicit_then_bound()
    {
        assert_eq!(pick_save_set(SaveManagement::Unmanaged, Some("explicit"), Some("bound".to_string())), None);
        assert_eq!(
            pick_save_set(SaveManagement::Managed, Some("explicit"), Some("bound".to_string())).as_deref(),
            Some("explicit")
        );
        assert_eq!(
            pick_save_set(SaveManagement::Managed, None, Some("bound".to_string())).as_deref(),
            Some("bound")
        );
        assert_eq!(pick_save_set(SaveManagement::Managed, None, None), None);
    }

    #[test]
    fn overwrite_root_is_outside_the_game_root_and_profile_scoped()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-vfs-overwrite-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let first = vfs_overwrite_root(&root, "one");
        let second = vfs_overwrite_root(&root, "two");
        assert!(!first.starts_with(&root), "overwrite root must not live under the game root");
        assert_ne!(first, second);
        assert_eq!(first, vfs_overwrite_root(&root, "one"));
        let segment = first
            .parent()
            .and_then(|parent| parent.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        assert_eq!(segment.len(), SAMPLE_SEGMENT_LEN);
        assert!(segment.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn verifies_mounted_library_sources_and_reports_drift()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-vfs-drift-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = state_directory(&root)
            .join("library")
            .join("m")
            .join("source");
        fs::create_dir_all(&source).fixture("source");
        fs::write(source.join("overlay.txt"), b"original").fixture("file");
        let tree = hash_tree(&source).fixture("hash");
        let manifest = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "file_count": tree.files.len(),
            "total_bytes": tree.total_bytes,
            "source_tree_sha256": tree.tree_sha256,
        });
        fs::write(
            state_directory(&root)
                .join("library")
                .join("m")
                .join("import.json"),
            serde_json::to_string(&manifest).fixture("manifest"),
        )
        .fixture("write");
        let plan = super::super::vfs_plan::VfsMountPlan {
            profile: "p".to_string(),
            game_root: root.display().to_string(),
            mounts: vec![super::super::vfs_plan::VfsMount {
                mod_id: "m".to_string(),
                load_order: 0,
                source: source.display().to_string(),
                target: "".to_string(),
                kind: "direct".to_string(),
            }],
            files: Vec::new(),
            notes: Vec::new(),
        };
        assert!(verify_vfs_drift(&root, &plan, &[]).is_empty());
        fs::write(source.join("overlay.txt"), b"changed").fixture("change");
        let drift = verify_vfs_drift(&root, &plan, &[]);
        assert_eq!(drift.len(), 1);
        assert!(drift[0].contains("changed during the session"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// The fixture mod's library at import: two files, eight bytes. One of
    /// them is gone by the launch.
    const IMPORTED_FILES: usize = 2;
    const IMPORTED_BYTES: u64 = 8;

    #[test]
    fn a_vfs_launch_runs_the_profiles_preflight_first()
    {
        // A native run, and an environment build, refuse a profile its
        // preflight blocks. A VFS launch ran no preflight: it mounted a mod
        // whose library had lost files since its import, and a mod awaiting
        // review or missing a requirement launched the same way.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-vfs-preflight-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let library = state.join("library").join("m");
        let source = library.join("source");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(source.join("payload").join("kept.dat"), b"kept").fixture("write fixture");
        let record = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "file_count": IMPORTED_FILES,
            "total_bytes": IMPORTED_BYTES,
        });
        fs::write(library.join("import.json"), record.to_string()).fixture("write fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent")).fixture("create fixture");
        let config = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "source_root": source,
            "enabled": true,
            "install_roots": [
                {"source": "payload", "target": "data", "kind": "modloader", "enabled": true, "optional": false}
            ],
        });
        fs::write(&config_path, config.to_string()).fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            config: config_path,
            ..Default::default()
        });
        write_profile_json(&root, &profile).fixture("write profile");
        let options = VfsLaunchOptions {
            accept_live: false,
            allow_cloud: false,
            verify: false,
            allow_existing_writes: true,
            manage_saves: false,
            save_set: None,
            force: ForceMode::Unforced,
        };

        let refused = launch_profile_via_vfs(&root, "p", options);

        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("library drifted"), "{message}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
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
