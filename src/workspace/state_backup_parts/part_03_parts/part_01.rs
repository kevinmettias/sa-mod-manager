fn game_root_key(game_root: &Path) -> String
{
    let canonical = game_root
        .canonicalize()
        .unwrap_or_else(|_| game_root.to_path_buf());
    let hash = sha256_bytes(
        canonical
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
            .as_bytes(),
    );
    return hash
        .trim_start_matches("sha256:")
        .chars()
        .take(EVIDENCE_SAMPLE_LIMIT)
        .collect();
}

fn object_store(target: StateBackupTarget<'_>) -> super::ContentStore
{
    return super::ContentStore::with_hex_names(scope_root(target).join("objects"));
}

fn write_manifest(
    directory: &Path,
    manifest: &StateBackupManifest,
) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(manifest)
        .map_err(|err| AppError::Tool(format!("serialize state backup manifest: {err}")))?;
    write_text_atomic(&directory.join("manifest.json"), &format!("{text}\n"))?;
    return Ok(());
}

fn latest_complete_manifest(
    target: StateBackupTarget<'_>,
) -> Result<Option<StateBackupManifest>, AppError>
{
    let mut latest: Option<StateBackupManifest> = None;
    for entry in list_state_backups(target)?
    {
        if entry.in_progress || entry.error.is_some()
        {
            continue;
        }
        let snapshot_directory_value_2 = snapshot_directory(target, &entry.id);
        if let Ok(manifest) = read_manifest(&snapshot_directory_value_2)
            && latest.as_ref().map(|current| manifest.id > current.id).unwrap_or(true)
        {
            latest = Some(manifest);
        }
    }
    return Ok(latest);
}

fn snapshot_directory(target: StateBackupTarget<'_>, id: &str) -> PathBuf
{
    return scope_root(target).join(id);
}

fn entry_from_manifest(manifest: &StateBackupManifest) -> StateBackupEntry
{
    return StateBackupEntry {
        id: manifest.id.clone(),
        scope: manifest.scope.clone(),
        game_root: manifest.game_root.clone(),
        reason: manifest.reason.clone(),
        created_unix: manifest.created_unix,
        trigger: manifest.trigger.clone(),
        in_progress: manifest.in_progress,
        files: manifest.files.len(),
        bytes: manifest.files.iter().map(|file| file.size).sum(),
        digest: Some(manifest.digest.clone()).filter(|digest| !digest.is_empty()),
        error: None,
    };
}

fn aggregate_digest(files: &[PlannedFile]) -> String
{
    let mut lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}|{}|{}", file.scope, file.path, file.sha256))
        .collect();
    lines.sort();
    return sha256_bytes(lines.join("\n").as_bytes());
}

fn snapshot_id() -> String
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = SNAPSHOT_COUNTER.fetch_add(1, Ordering::Relaxed);
    return format!("{:020}-{}-{sequence:03}", nanos, std::process::id());
}

fn scope_key(target: StateBackupTarget<'_>) -> &'static str
{
    return match target
    {
        StateBackupTarget::Game(_) => "game",
        StateBackupTarget::Global => "global",
    };
}

fn game_root_string(target: StateBackupTarget<'_>) -> Option<String>
{
    return match target
    {
        StateBackupTarget::Game(game_root) => {
            Some(game_root.display().to_string())
        }
        StateBackupTarget::Global => None,
    };
}

fn gc_objects(target: StateBackupTarget<'_>) -> Result<(), AppError>
{
    let root = scope_root(target);
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    if let Ok(entries) = fs::read_dir(&root)
    {
        for entry in entries.flatten()
        {
            if !entry.path().is_dir()
            {
                continue;
            }
            collect_referenced_hashes(&entry.path(), &mut referenced);
        }
    }
    let objects = root.join("objects");
    let Ok(entries) = fs::read_dir(&objects) else {
        return Ok(());
    };
    for entry in entries.flatten()
    {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !referenced.contains(&name)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
    return Ok(());
}

struct RestoreGuard;

impl RestoreGuard
{
    fn new() -> Self
    {
        // atomic-ordering: allow: the flag only suppresses an advisory automatic snapshot; a stale read costs one skipped snapshot, never data
        RESTORING.store(true, Ordering::Relaxed);
        return Self;
    }
}

impl Drop for RestoreGuard
{
    fn drop(&mut self)
    {
        // atomic-ordering: allow: the flag only suppresses an advisory automatic snapshot; a stale read costs one skipped snapshot, never data
        RESTORING.store(false, Ordering::Relaxed);
    }
}

/// Add the object hashes a backup manifest references.
fn collect_referenced_hashes(directory: &Path, referenced: &mut BTreeSet<String>)
{
    let Ok(manifest) = read_manifest(directory) else {
        return;
    };
    for file in manifest.files
    {
        referenced.insert(
            file.sha256
                .trim_start_matches("sha256:")
                .to_ascii_lowercase(),
        );
    }
}

fn read_manifest(directory: &Path) -> Result<StateBackupManifest, AppError>
{
    let path = directory.join("manifest.json");
    let text = read_capped(&path, MANIFEST_MAX_BYTES)
        .with_context(|| format!("read state backup manifest {}", path.display()))?;
    let manifest: StateBackupManifest = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!(
            "invalid state backup manifest {}: {err}",
            path.display()
        ))
    })?;
    if manifest.version != MANIFEST_VERSION
    {
        return Err(AppError::Usage(format!(
            "state backup {} uses unsupported version {}",
            path.display(),
            manifest.version
        )));
    }
    return Ok(manifest);
}
