//! The cooperative hook side: heartbeat manifest, request polling and capture into manager-owned staging.

use super::super::transaction::process_start_ticks;
use super::{log_warn, AppError, RuntimeBridgeManifest, BRIDGE_VERSION, unix_now, REQUIRED_CAPTURE_CAPABILITY, fs, runtime_root, write_text_atomic, bridge_path, RuntimeCaptureRequest, artifacts_root, OsStr, safe_name, copy_tree_contents, hash_tree, PathBuf, requests_root, has_extension_equal_to, response_path, read_runtime_request, RuntimeCaptureResponse, responses_root};

pub(super) fn write_hook_manifest(config: &RuntimeHookConfig) -> Result<(), AppError>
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

pub(super) fn hook_capture(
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

/// Run a cooperative external hook beside a game process. It writes a
/// heartbeat manifest, processes capture requests into manager-owned staging,
/// and never injects into or alters the game. `once` exists for tests and
/// one-shot integrations; otherwise it runs until terminated.
pub(crate) fn run_runtime_hook(config: RuntimeHookConfig) -> Result<(), AppError>
{
    if config.save_roots.is_empty()
    {
        return Err(AppError::Usage(
            "runtime hook needs at least one save root".to_string(),
        ));
    }
    for root in &config.save_roots
    {
        if !root.is_dir()
        {
            return Err(AppError::Usage(format!(
                "runtime hook save root is not a directory: {}",
                root.display()
            )));
        }
    }
    let heartbeat = config.heartbeat_secs.max(1);
    return loop
    {
        write_hook_manifest(&config)?;
        if config.once
        {
            let handled = process_hook_requests(&config)?;
            if handled == 0
            {
                log_warn!("runtime hook one-shot poll found no pending request");
            }
            break Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(heartbeat));
    };
}

pub(super) fn process_hook_requests(config: &RuntimeHookConfig) -> Result<usize, AppError>
{
    let request_dir = requests_root(&config.game_root);
    let Ok(entries) = fs::read_dir(&request_dir)
    else
    {
        return Ok(0);
    };
    let mut handled = 0usize;
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if !has_extension_equal_to(&path, "json")
        {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(OsStr::to_str)
            .map(str::to_string)
        else
        {
            continue;
        };
        if response_path(&config.game_root, &id).exists()
        {
            continue;
        }
        let request = match read_runtime_request(&config.game_root, &id)
        {
            Ok(request) => request,
            Err(err) =>
            {
                log_warn!("runtime hook skipped unreadable request {id}: {err}");
                continue;
            }
        };
        let response = match hook_capture(config, &request)
        {
            Ok((sha256, artifact_root)) => RuntimeCaptureResponse {
                version: BRIDGE_VERSION,
                request_id: request.id.clone(),
                status: "ok".to_string(),
                artifact_root: Some(artifact_root),
                format: Some("runtime-save-tree".to_string()),
                sha256: Some(sha256),
                captured_unix: unix_now(),
                error: None,
                notes: Vec::new(),
            },
            Err(err) => RuntimeCaptureResponse {
                version: BRIDGE_VERSION,
                request_id: request.id.clone(),
                status: "error".to_string(),
                artifact_root: None,
                format: None,
                sha256: None,
                captured_unix: unix_now(),
                error: Some(format!("{err}")),
                notes: Vec::new(),
            },
        };
        fs::create_dir_all(responses_root(&config.game_root))?;
        let text = serde_json::to_string_pretty(&response)
            .map_err(|err| AppError::Tool(format!("serialize runtime response: {err}")))?;
            let response_path_value = response_path(&config.game_root, &id);
        write_text_atomic(
            &response_path_value,
            &format!("{text}\n"),
        )?;
        handled = handled.saturating_add(1);
    }
    return Ok(handled);
}
