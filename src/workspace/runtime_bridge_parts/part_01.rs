use crate::prelude::*;
use super::transaction::{is_process_alive_with_identity, process_start_ticks};

const BRIDGE_VERSION: u32 = 1;
/// A heartbeat older than this means the hook is not running or is wedged.
pub(crate) const BRIDGE_STALE_SECS: u64 = 30;
const REQUIRED_CAPTURE_CAPABILITY: &str = "save-capture";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct RuntimeBridgeManifest
{
    pub(crate) version: u32,
    /// Adapter id the hook instruments (`gta-sa`, `gta-iv`, ...).
    pub(crate) adapter: String,
    pub(crate) pid: u32,
    /// Process creation timestamp, so a recycled PID is not trusted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pid_start: Option<u64>,
    pub(crate) started_unix: u64,
    pub(crate) heartbeat_unix: u64,
    #[serde(default)]
    pub(crate) capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) profile: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) save_roots: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RuntimeBridgeStatus
{
    pub(crate) path: String,
    pub(crate) present: bool,
    pub(crate) valid: bool,
    pub(crate) alive: bool,
    pub(crate) stale: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) adapter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) heartbeat_age_secs: Option<u64>,
    pub(crate) capabilities: Vec<String>,
    /// The bridge may serve a capture request for this profile right now.
    pub(crate) active: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

fn response_path(game_root: &Path, id: &str) -> PathBuf
{
    return responses_root(game_root).join(format!("{}.json", safe_name(id)));
}

fn responses_root(game_root: &Path) -> PathBuf
{
    return runtime_root(game_root).join("responses");
}

/// Read and validate the bridge manifest. A missing manifest is a normal state,
/// not an error; malformed content makes `valid` false with a note.
pub(crate) fn runtime_bridge_status(
    game_root: &Path,
    expected_profile: Option<&str>,
) -> RuntimeBridgeStatus
{
    let path = bridge_path(game_root);
    let mut status = RuntimeBridgeStatus {
        path: path.display().to_string(),
        present: false,
        valid: false,
        alive: false,
        stale: false,
        adapter: None,
        pid: None,
        heartbeat_age_secs: None,
        capabilities: Vec::new(),
        active: false,
        notes: Vec::new(),
    };
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES)
    else
    {
        status.notes.push(
            "no runtime bridge manifest; a hook has not registered for this game root"
                .to_string(),
        );
        return status;
    };
    status.present = true;
    let manifest: RuntimeBridgeManifest = match serde_json::from_str(&text)
    {
        Ok(manifest) => manifest,
        Err(err) =>
        {
            status.notes.push(format!("bridge manifest is invalid: {err}"));
            return status;
        }
    };
    status.adapter = Some(manifest.adapter.clone());
    status.pid = Some(manifest.pid);
    status.capabilities = manifest.capabilities.clone();
    if manifest.version != BRIDGE_VERSION
    {
        status.notes.push(format!(
            "bridge manifest version {} is not supported (expected {BRIDGE_VERSION})",
            manifest.version
        ));
        return status;
    }
    if manifest.pid_start.is_none()
    {
        status
            .notes
            .push("bridge manifest records no process creation time".to_string());
    }
    status.alive = is_process_alive_with_identity(manifest.pid, manifest.pid_start);
    if !status.alive
    {
        status
            .notes
            .push("the bridge process is not running or its identity changed".to_string());
    }
    let now = unix_now();
    status.heartbeat_age_secs = Some(now.saturating_sub(manifest.heartbeat_unix));
    status.stale = now.saturating_sub(manifest.heartbeat_unix) > BRIDGE_STALE_SECS;
    if manifest.heartbeat_unix > now.saturating_add(BRIDGE_STALE_SECS)
    {
        status
            .notes
            .push("bridge heartbeat is in the future; clock or manifest is suspect".to_string());
        status.stale = true;
    }
    if status.stale
    {
        status.notes.push(format!(
            "bridge heartbeat is older than {BRIDGE_STALE_SECS} seconds"
        ));
    }
    if !manifest
        .capabilities
        .iter()
        .any(|capability| capability == REQUIRED_CAPTURE_CAPABILITY)
    {
        status.notes.push(format!(
            "bridge does not declare the `{REQUIRED_CAPTURE_CAPABILITY}` capability"
        ));
    }
    let adapter_matches = discover_install_at(game_root)
        .map(|install| install.adapter.as_str() == manifest.adapter)
        .unwrap_or(true);
    if !adapter_matches
    {
        status.notes.push(format!(
            "bridge adapter `{}` does not match the detected install",
            manifest.adapter
        ));
    }
    let profile_matches = expected_profile
        .map(|expected| manifest.profile.as_deref() == Some(expected))
        .unwrap_or(true);
    if !profile_matches
    {
        status.notes.push(format!(
            "bridge is registered for profile `{}`, not the requested profile",
            manifest.profile.as_deref().unwrap_or("(none)")
        ));
    }
    status.valid = true;
    status.active = status.alive
        && !status.stale
        && manifest.pid_start.is_some()
        && adapter_matches
        && profile_matches
        && manifest
            .capabilities
            .iter()
            .any(|capability| capability == REQUIRED_CAPTURE_CAPABILITY);
    return status;
}

pub(crate) fn request_runtime_capture(
    request: RuntimeCaptureSpec<'_>,
) -> Result<RuntimeCaptureRequestReport, AppError>
{
    let RuntimeCaptureSpec {
        game_root,
        profile,
        save_set,
        reason,
        make_active,
    } = request;
    let status = runtime_bridge_status(game_root, Some(profile));
    if !status.active
    {
        return Err(AppError::Usage(format!(
            "runtime bridge is not active for profile `{profile}`: {}",
            if status.notes.is_empty()
            {
                "no usable bridge".to_string()
            }
            else
            {
                status.notes.join("; ")
            }
        )));
    }
    let id = {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let sequence = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        format!("req-{}-{}-{sequence}", std::process::id(), unix_now())
    };
    let artifact_root = artifacts_root(game_root).join(safe_name(&id));
    fs::create_dir_all(&artifact_root)?;
    let request = RuntimeCaptureRequest {
        version: BRIDGE_VERSION,
        id: id.clone(),
        created_unix: unix_now(),
        profile: profile.to_string(),
        save_set: save_set.to_string(),
        reason: reason.to_string(),
        artifact_root: artifact_root.display().to_string(),
        make_active,
        capabilities: vec![REQUIRED_CAPTURE_CAPABILITY.to_string()],
    };
    fs::create_dir_all(requests_root(game_root))?;
    let path = request_path(game_root, &id);
    let text = serde_json::to_string_pretty(&request)
        .map_err(|err| AppError::Tool(format!("serialize runtime request: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(RuntimeCaptureRequestReport {
        request,
        path: path.display().to_string(),
    });
}

pub(crate) fn read_runtime_request(
    game_root: &Path,
    id: &str,
) -> Result<RuntimeCaptureRequest, AppError>
{
    let path = request_path(game_root, id);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read runtime request {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid runtime request: {err}")));
}

fn write_hook_manifest(config: &RuntimeHookConfig) -> Result<(), AppError>
{
    let Some(pid_start) = process_start_ticks(config.pid)
    else
    {
        return Err(AppError::Usage(format!(
            "cannot determine the creation time of process {}; refusing to register an unverifiable hook",
            config.pid
        )));
    };
    let manifest = RuntimeBridgeManifest {
        version: BRIDGE_VERSION,
        adapter: config.adapter.clone(),
        pid: config.pid,
        pid_start: Some(pid_start),
        started_unix: unix_now(),
        heartbeat_unix: unix_now(),
        capabilities: vec![REQUIRED_CAPTURE_CAPABILITY.to_string()],
        profile: config.profile.clone(),
        save_roots: config
            .save_roots
            .iter()
            .map(|root| root.display().to_string())
            .collect(),
    };
    fs::create_dir_all(runtime_root(&config.game_root))?;
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize bridge manifest: {err}")))?;
    write_text_atomic(&bridge_path(&config.game_root), &format!("{text}\n"))?;
    return Ok(());
}

fn hook_capture(
    config: &RuntimeHookConfig,
    request: &RuntimeCaptureRequest,
) -> Result<(String, String), AppError>
{
    let allowed = fs::canonicalize(artifacts_root(&config.game_root)).map_err(|err| {
        AppError::Usage(format!("manager artifact directory is unreadable: {err}"))
    })?;
    let staging = fs::canonicalize(&request.artifact_root).map_err(|err| {
        AppError::Usage(format!("request staging directory is unreadable: {err}"))
    })?;
    if !staging.starts_with(&allowed)
    {
        return Err(AppError::Usage(format!(
            "request staging directory {} is outside the manager artifact directory",
            staging.display()
        )));
    }
    for (index, root) in config.save_roots.iter().enumerate()
    {
        if !root.is_dir()
        {
            return Err(AppError::Usage(format!(
                "configured save root is not a directory: {}",
                root.display()
            )));
        }
        let label = root
            .file_name()
            .and_then(OsStr::to_str)
            .map(safe_name)
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| format!("root-{index}"));
        let destination = staging.join(format!("{index}-{label}"));
        copy_tree_contents(root, &destination)?;
    }
    let tree = hash_tree(&staging)?;
    return Ok((
        tree.tree_sha256,
        staging.display().to_string(),
    ));
}

fn runtime_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("runtime");
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct RuntimeCaptureRequest
{
    pub(crate) version: u32,
    pub(crate) id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    pub(crate) save_set: String,
    pub(crate) reason: String,
    /// The only directory the manager will read a response's artifact from.
    pub(crate) artifact_root: String,
    pub(crate) make_active: bool,
    #[serde(default)]
    pub(crate) capabilities: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RuntimeCaptureRequestReport
{
    pub(crate) request: RuntimeCaptureRequest,
    pub(crate) path: String,
}

/// Ask an active bridge to capture the live save state into a manager-owned
/// staging directory.
/// One runtime-capture request: which install and profile, which save set,
/// why, and whether the captured revision becomes active.
pub(crate) struct RuntimeCaptureSpec<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile: &'a str,
    pub(crate) save_set: &'a str,
    pub(crate) reason: &'a str,
    pub(crate) make_active: bool,
}

fn bridge_path(game_root: &Path) -> PathBuf
{
    return runtime_root(game_root).join("bridge.json");
}

fn requests_root(game_root: &Path) -> PathBuf
{
    return runtime_root(game_root).join("requests");
}

#[derive(Clone, Debug)]
pub(crate) struct RuntimeHookConfig
{
    pub(crate) game_root: PathBuf,
    pub(crate) adapter: String,
    pub(crate) profile: Option<String>,
    /// The game process the hook stands beside; its creation time is recorded.
    pub(crate) pid: u32,
    pub(crate) save_roots: Vec<PathBuf>,
    /// Process one poll and return, for tests and one-shot integrations.
    pub(crate) once: bool,
    pub(crate) heartbeat_secs: u64,
}

fn artifacts_root(game_root: &Path) -> PathBuf
{
    return runtime_root(game_root).join("artifacts");
}

fn request_path(game_root: &Path, id: &str) -> PathBuf
{
    return requests_root(game_root).join(format!("{}.json", safe_name(id)));
}
