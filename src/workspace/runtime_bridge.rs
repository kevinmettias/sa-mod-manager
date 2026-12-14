//! The game runtime bridge contract.
//!
//! A runtime hook is a separate process that can capture live in-game state the
//! manager cannot see by itself. This module defines the file protocol between
//! that hook and the manager: a heartbeat manifest, a request naming a staging
//! directory the manager controls, and a response that must name that exact
//! directory. The manager validates the process identity and heartbeat before
//! trusting a bridge, hashes the captured tree, and imports it as a runtime
//! revision; the hook never gets to name an arbitrary path the manager reads.
//!
//! This is the contract and its manager side. Shipping an actual in-game hook
//! remains a per-game integration.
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

fn process_hook_requests(config: &RuntimeHookConfig) -> Result<usize, AppError>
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
        handled += 1;
    }
    return Ok(handled);
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct RuntimeCaptureResponse
{
    pub(crate) version: u32,
    pub(crate) request_id: String,
    /// `ok` or `error`.
    pub(crate) status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) artifact_root: Option<String>,
    #[serde(default)]
    pub(crate) format: Option<String>,
    #[serde(default)]
    pub(crate) sha256: Option<String>,
    pub(crate) captured_unix: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RuntimeCaptureIngestReport
{
    pub(crate) request_id: String,
    pub(crate) revision: String,
    pub(crate) artifact_root: String,
    pub(crate) sha256: String,
    pub(crate) format: Option<String>,
    pub(crate) made_active: bool,
}

/// Consume a bridge response and import its staging tree as a runtime revision.
/// The response must name the request's own staging directory; a path anywhere
/// else is refused rather than read.
pub(crate) fn ingest_runtime_response(
    game_root: &Path,
    request_id: &str,
) -> Result<RuntimeCaptureIngestReport, AppError>
{
    let request = read_runtime_request(game_root, request_id)?;
    let path = response_path(game_root, request_id);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read runtime response {}", path.display()))?;
    let response: RuntimeCaptureResponse = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid runtime response: {err}")))?;
    if response.version != BRIDGE_VERSION
    {
        return Err(AppError::Usage(format!(
            "runtime response version {} is not supported",
            response.version
        )));
    }
    if response.request_id != request.id
    {
        return Err(AppError::Usage(format!(
            "runtime response names `{}`, not request `{request_id}`",
            response.request_id
        )));
    }
    if response.status != "ok"
    {
        return Err(AppError::Tool(format!(
            "runtime bridge capture failed: {}",
            response
                .error
                .as_deref()
                .unwrap_or("no error detail supplied")
        )));
    }
    let artifact = response.artifact_root.as_deref().ok_or_else(|| {
        AppError::Usage("runtime response does not name an artifact directory".to_string())
    })?;
    let expected = fs::canonicalize(&request.artifact_root).map_err(|err| {
        AppError::Usage(format!(
            "request staging directory {} is unreadable: {err}",
            request.artifact_root
        ))
    })?;
    let actual = fs::canonicalize(artifact).map_err(|err| {
        AppError::Usage(format!("runtime artifact directory is unreadable: {err}"))
    })?;
    if actual != expected
    {
        return Err(AppError::Usage(format!(
            "runtime response artifact `{}` is not the request's staging directory `{}`; refusing to read it",
            actual.display(),
            expected.display()
        )));
    }
    if !actual.is_dir()
    {
        return Err(AppError::Usage(
            "runtime artifact is not a directory of captured files".to_string(),
        ));
    }
    let tree = hash_tree(&actual)?;
    if let Some(expected_hash) = response
        .sha256
        .as_deref()
        .map(str::trim)
        .filter(|hash| !hash.is_empty())
        && expected_hash != tree.tree_sha256
    {
        return Err(AppError::Usage(format!(
            "runtime artifact hash {expected_hash} does not match the captured tree {}",
            tree.tree_sha256
        )));
    }
    let revision = import_save_revision(ImportSaveRevision {
        game_root,
        save_set: &request.save_set,
        source_root: &actual,
        reason: &request.reason,
        source_label: "runtime-bridge",
        label: Some(&request.reason),
        tags: &["runtime".to_string()],
        provider: Some("runtime"),
        format: response.format.as_deref(),
        make_active: request.make_active,
    })?;
    return Ok(RuntimeCaptureIngestReport {
        request_id: request.id,
        revision: revision.id,
        artifact_root: actual.display().to_string(),
        sha256: tree.tree_sha256,
        format: response.format,
        made_active: request.make_active,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the runtime capture under judgment is what these name.
    const FIRST_MONEY: i32 = 11_000;
    const FIRST_MISSIONS: u32 = 5;
    const SECOND_MONEY: i32 = 9_000;
    const SECOND_MISSIONS: u32 = 3;
    const THIRD_MONEY: i32 = 9_500;
    const THIRD_MISSIONS: u32 = 4;

    #[test]
    fn refuses_a_stale_or_incapable_bridge()
    {
        let root = fixture();
        let missing = runtime_bridge_status(&root, Some("p"));
        assert!(!missing.present && !missing.active);
        write_bridge(&root, unix_now(), &["telemetry"]);
        let status = runtime_bridge_status(&root, Some("p"));
        assert!(status.valid && status.alive && !status.stale);
        assert!(!status.active);
        assert!(
            status
                .notes
                .iter()
                .any(|note| note.contains("save-capture")),
            "{:?}",
            status.notes
        );
        assert!(
            request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "test",
            make_active: false,
        }).is_err()
        );

        write_bridge(
            &root,
            unix_now().saturating_sub(BRIDGE_STALE_SECS + 1),
            &["save-capture"],
        );
        let status = runtime_bridge_status(&root, Some("p"));
        assert!(status.stale && !status.active);
        assert!(
            request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "test",
            make_active: false,
        }).is_err()
        );

        // Unknown process identity fails closed even with a fresh heartbeat.
        let manifest = serde_json::json!({
            "version": 1,
            "adapter": "gta-sa",
            "pid": std::process::id(),
            "started_unix": unix_now(),
            "heartbeat_unix": unix_now(),
            "capabilities": ["save-capture"],
            "profile": "p",
        });
        fs::write(
            bridge_path(&root),
            serde_json::to_string_pretty(&manifest).fixture("manifest"),
        )
        .fixture("write bridge");
        let status = runtime_bridge_status(&root, Some("p"));
        assert!(status.alive && !status.active);
        assert!(
            status
                .notes
                .iter()
                .any(|note| note.contains("creation time")),
            "{:?}",
            status.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_cooperative_hook_serves_a_capture_request()
    {
        let root = fixture();
        write_bridge(&root, unix_now(), &["save-capture"]);
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("live");
            let sample_save_bytes_value_4 =
            super::super::save_inspect::sample_save_bytes(FIRST_MONEY, FIRST_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_4,
        )
        .fixture("save");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("set");
        let request = request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "hook test",
            make_active: false,
        })
            .fixture("request");
        run_runtime_hook(RuntimeHookConfig {
            game_root: root.clone(),
            adapter: "gta-sa".to_string(),
            profile: Some("p".to_string()),
            pid: std::process::id(),
            save_roots: vec![live.clone()],
            once: true,
            heartbeat_secs: 1,
        })
        .fixture("hook");
        let ingested = ingest_runtime_response(&root, &request.request.id)
            .fixture("ingest");
        assert_eq!(ingested.format.as_deref(), Some("runtime-save-tree"));
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index
                .revisions
                .iter()
                .any(|revision| revision.id == ingested.revision
                    && revision.capture_provider.as_deref() == Some("runtime"))
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn requests_and_ingests_a_runtime_capture_from_its_own_staging_directory()
    {
        let root = fixture();
        write_bridge(&root, unix_now(), &["save-capture"]);
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("live");
            let sample_save_bytes_value_3 =
            super::super::save_inspect::sample_save_bytes(SECOND_MONEY, SECOND_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_3,
        )
        .fixture("save");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("set");

        let report =
            request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "after mission",
            make_active: true,
        })
                .fixture("request");
        let staging = PathBuf::from(&report.request.artifact_root);
            let sample_save_bytes_value_2 =
            super::super::save_inspect::sample_save_bytes(THIRD_MONEY, THIRD_MISSIONS);
        fs::write(
            staging.join("GTASAsf2.b"),sample_save_bytes_value_2,
        )
        .fixture("captured save");
        let tree = hash_tree(&staging).fixture("hash");
        let response = serde_json::json!({
            "version": 1,
            "request_id": report.request.id,
            "status": "ok",
            "artifact_root": staging,
            "format": "runtime-save-tree",
            "sha256": tree.tree_sha256,
            "captured_unix": unix_now(),
        });
        fs::create_dir_all(responses_root(&root)).fixture("responses");
            let response_path_value_2 = response_path(&root, &report.request.id);
        fs::write(
            response_path_value_2,
            serde_json::to_string_pretty(&response).fixture("response"),
        )
        .fixture("write response");

        let ingested = ingest_runtime_response(&root, &report.request.id).fixture("ingest");
        assert!(ingested.made_active);
        assert_eq!(ingested.format.as_deref(), Some("runtime-save-tree"));
        let index = read_save_set_index(&root, "main").fixture("index");
        let revision = index
            .revisions
            .iter()
            .find(|revision| revision.id == ingested.revision)
            .fixture("revision");
        assert_eq!(revision.capture_provider.as_deref(), Some("runtime"));
        assert_eq!(
            revision.capture_format.as_deref(),
            Some("runtime-save-tree")
        );
        assert_eq!(index.active.as_deref(), Some(ingested.revision.as_str()));

        // A response may not redirect the manager to an arbitrary directory.
        let report =
            request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "again",
            make_active: false,
        })
                .fixture("request");
        fs::create_dir_all(root.join("elsewhere")).fixture("elsewhere");
        let response = serde_json::json!({
            "version": 1,
            "request_id": report.request.id,
            "status": "ok",
            "artifact_root": root.join("elsewhere"),
            "captured_unix": unix_now(),
        });
            let response_path_value = response_path(&root, &report.request.id);
        fs::write(
            response_path_value,
            serde_json::to_string_pretty(&response).fixture("response"),
        )
        .fixture("write response");
        let error = ingest_runtime_response(&root, &report.request.id)
            .expect_err("arbitrary path");
        assert!(format!("{error}").contains("not the request's staging directory"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-runtime-bridge-{}-{}-{unique}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(state_directory(&root).join("runtime")).fixture("runtime");
        return root;
    }

    fn write_bridge(root: &Path, heartbeat_unix: u64, capabilities: &[&str])
    {
        let manifest = serde_json::json!({
            "version": 1,
            "adapter": "gta-sa",
            "pid": std::process::id(),
            "pid_start": process_start_ticks(std::process::id()),
            "started_unix": unix_now(),
            "heartbeat_unix": heartbeat_unix,
            "capabilities": capabilities,
            "profile": "p",
            "save_roots": ["live"],
        });
        fs::write(
            bridge_path(root),
            serde_json::to_string_pretty(&manifest).fixture("manifest"),
        )
        .fixture("write bridge");
    }
}
