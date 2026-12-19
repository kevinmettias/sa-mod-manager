//! The hook's heartbeat manifest and the manager's validation of it into a bridge status.

use super::super::transaction::is_process_alive_with_identity;
use super::{Serialize, Deserialize, Path, bridge_path, read_capped, MAX_CONTROL_FILE_BYTES, BRIDGE_VERSION, unix_now, BRIDGE_STALE_SECS, REQUIRED_CAPTURE_CAPABILITY};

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
    let adapter_matches = crate::game::GameContext::resolve(game_root)
        .game_identity()
        .map(|identity| identity.eq_ignore_ascii_case(&manifest.adapter))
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
