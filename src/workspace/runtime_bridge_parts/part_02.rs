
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
