//! Issuing a save-capture request to an active bridge, and reading a request back.

use super::{Serialize, Deserialize, AppError, runtime_bridge_status, unix_now, artifacts_root, safe_name, fs, BRIDGE_VERSION, REQUIRED_CAPTURE_CAPABILITY, requests_root, request_path, write_text_atomic, Path, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES};

pub fn request_runtime_capture(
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuntimeCaptureRequest
{
    pub version: u32,
    pub id: String,
    pub created_unix: u64,
    pub profile: String,
    pub save_set: String,
    pub reason: String,
    /// The only directory the manager will read a response's artifact from.
    pub artifact_root: String,
    pub make_active: bool,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RuntimeCaptureRequestReport
{
    pub request: RuntimeCaptureRequest,
    pub path: String,
}

/// Ask an active bridge to capture the live save state into a manager-owned
/// staging directory.
/// One runtime-capture request: which install and profile, which save set,
/// why, and whether the captured revision becomes active.
pub struct RuntimeCaptureSpec<'a>
{
    pub game_root: &'a Path,
    pub profile: &'a str,
    pub save_set: &'a str,
    pub reason: &'a str,
    pub make_active: bool,
}
