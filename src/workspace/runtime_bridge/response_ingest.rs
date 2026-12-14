//! Validating a bridge response and importing its staging tree as a runtime save revision.

use super::{Serialize, Deserialize, Path, AppError, read_runtime_request, response_path, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, BRIDGE_VERSION, fs, hash_tree, import_save_revision, ImportSaveRevision};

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
