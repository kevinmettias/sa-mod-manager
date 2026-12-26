//! Writing a revision's files back into live save roots: verifying every source first, pairing roots by label, refusing machine state.

use super::{Path, SaveRootManifest, SaveFileManifest, PathBuf, AppError, is_unowned_save_path, is_manifest_path_safe, sha256_file, BTreeSet, collect_files_recursive, normalize_path, ErrorContext, fs, copy_file_atomic, SaveRootSource, read_save_set_index, revision_directory, BTreeMap, save_content_store, SaveRecency, effective_mtimes, file_mtime_nanos, set_file_mtime_nanos};

/// Make `root` match the manifest: remove files the manifest does not name,
/// then copy every named file from `source_for` and verify its hash. Only files
/// are touched; unrelated directories are left in place and empty ones are not
/// removed. The player's media, which a set does not own, are neither written
/// (an earlier revision may list them) nor removed.
pub(crate) fn replace_root_from_sources(
    game_root: &Path,
    root: &Path,
    manifest: &SaveRootManifest,
    source_for: impl Fn(&SaveFileManifest) -> PathBuf,
) -> Result<usize, AppError>
{
    let recency = SaveRecency::for_game(game_root);
    return replace_root_from_sources_at(&recency, root, manifest, source_for, None);
}

fn replace_root_from_sources_at(
    recency: &SaveRecency,
    root: &Path,
    manifest: &SaveRootManifest,
    source_for: impl Fn(&SaveFileManifest) -> PathBuf,
    default_time_nanos: Option<u64>,
) -> Result<usize, AppError>
{
    let files: Vec<&SaveFileManifest> =
        manifest.files.iter().filter(|file| !is_unowned_save_path(&file.path)).collect();
    // Verify every source against the manifest before touching the root. A
    // corrupt or missing object must fail the restore while the destination is
    // still the previous state, not after some files were already replaced.
    for file in &files
    {
        if !is_manifest_path_safe(&file.path)
        {
            return Err(AppError::Usage(format!(
                "unsafe save path in manifest: {}",
                file.path
            )));
        }
        let source = source_for(file);
        if !source.is_file()
        {
            return Err(AppError::Tool(format!(
                "restore source for {} is missing: {}",
                file.path,
                source.display()
            )));
        }
        let actual = sha256_file(&source)?;
        if actual != file.sha256
        {
            return Err(AppError::Tool(format!(
                "restore source for {} does not match its manifest hash (expected {}, found {})",
                file.path, file.sha256, actual
            )));
        }
    }
    let keep: BTreeSet<&str> = files.iter().map(|file| file.path.as_str()).collect();
    if root.is_dir()
    {
        for file in collect_files_recursive(root)?
        {
            let Ok(relative) = file.strip_prefix(root) else {
                continue;
            };
            let path = normalize_path(&relative.to_string_lossy());
            if keep.contains(path.as_str()) || is_unowned_save_path(&path)
            {
                continue;
            }
            fs::remove_file(&file)
                .with_context(|| format!("remove {}", file.display()))?;
        }
    }
    else
    {
        fs::create_dir_all(root)?;
    }
    let mut restored = 0usize;
    let mut unchanged: BTreeSet<String> = BTreeSet::new();
    for file in &files
    {
        let source = source_for(file);
        let destination = root.join(&file.path);
        // A file that already holds these bytes is left as it is. Rewriting
        // it gave every save a new modification time, and a cloud-save client
        // watching the folder read each one as changed.
        if destination.is_file() && sha256_file(&destination).is_ok_and(|actual| actual == file.sha256)
        {
            unchanged.insert(file.path.clone());
            restored = restored.saturating_add(1);
            continue;
        }
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        // Players mark saves read-only to keep them; Windows refuses to
        // replace such a file, and the restore would stop half way.
        sa_mod_manager_file_system::clear_read_only(&destination)
            .with_context(|| format!("make {} writable", destination.display()))?;
        copy_file_atomic(&source, &destination)?;
        let actual = sha256_file(&destination)?;
        if actual != file.sha256
        {
            return Err(AppError::Tool(format!(
                "restored save {} does not match its manifest hash",
                destination.display()
            )));
        }
        restored = restored.saturating_add(1);
    }
    // Put every save's modification time back where the manifest recorded it.
    // A file whose bytes were already right still needs this: the cloud-save
    // client rewrites the changed saves' times to the same second when it
    // syncs them, and GTA IV loads the newest file it finds.
    let effective = effective_mtimes(
        recency,
        &files,
        |file| {
            if unchanged.contains(&file.path)
            {
                return file_mtime_nanos(&root.join(&file.path));
            }
            return None;
        },
        |file| Some(source_for(file)),
        default_time_nanos,
    );
    for (path, nanos) in effective
    {
        set_file_mtime_nanos(&root.join(&path), nanos)?;
    }
    return Ok(restored);
}

/// Restore a root from a snapshot directory (session pre-images).
pub(crate) fn replace_root_from_manifest(
    game_root: &Path,
    root: &Path,
    snapshot_dir: &Path,
    manifest: &SaveRootManifest,
) -> Result<usize, AppError>
{
    return replace_root_from_sources(game_root, root, manifest, |file| {
        snapshot_dir.join(&file.path)
    });
}

/// Materialize one revision into the live roots. The caller owns the
/// pre-session snapshot and restoration.
pub(crate) fn materialize_revision(
    game_root: &Path,
    name: &str,
    revision_id: &str,
    roots: &[SaveRootSource<'_>],
) -> Result<usize, AppError>
{
    let index = read_save_set_index(game_root, name)?;
    let Some(revision) = index.revisions.iter().find(|entry| entry.id == revision_id) else {
        return Err(AppError::Usage(format!(
            "save set `{name}` has no revision `{revision_id}`"
        )));
    };
    // A revision only restores into a live save root when its provider says it
    // represents save files. Emulator/XVPE machine state and recorded inputs
    // are import-only history; writing them into a save folder would corrupt
    // the profile's saves instead of restoring them.
    let provider = revision
        .capture_provider
        .as_deref()
        .unwrap_or("save-file");
    let Some(descriptor) = super::super::capture_bridge::capture_provider_descriptor(provider)
    else
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` names unknown capture provider `{provider}`; refusing to \
             restore it into a save root"
        )));
    };
    if !descriptor.file_state
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` was captured by `{}` and does not represent save files; it \
             cannot be restored into a save root",
            descriptor.kind
        )));
    }
    if revision.roots.len() != roots.len()
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` has {} root(s) but {} were provided",
            revision.roots.len(),
            roots.len()
        )));
    }
    let directory = revision_directory(game_root, name, revision_id);
    // Pair by stable labels, not array position: two roots supplied in a
    // different order must not receive each other's contents. Unlabeled legacy
    // revisions fall back to position.
    let mut by_label: BTreeMap<&str, (usize, &SaveRootManifest)> = BTreeMap::new();
    let mut labels_complete = true;
    for (position, manifest) in revision.roots.iter().enumerate()
    {
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if manifest.label.trim().is_empty()
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            || by_label
                .insert(manifest.label.as_str(), (position, manifest))
                .is_some()
        {
            labels_complete = false;
            break;
        }
    }
    let unlabeled = revision
        .roots
        .iter()
        .all(|manifest| manifest.label.trim().is_empty());
    let single_root = revision.roots.len() == 1;
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if !labels_complete && !unlabeled && !single_root
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` has missing or duplicate root labels; it cannot be \
             materialized safely"
        )));
    }
    let manifest_at = |index: usize| {
        return revision
            .roots
            .get(index)
            .map(|manifest| (index, manifest))
            .ok_or_else(|| AppError::Usage(format!("revision `{revision_id}` has no root {index}")));
    };
    let context = crate::game::GameContext::resolve(game_root);
    if let Some(spec) = context.plugins_spec()
    {
        let roots_json: Vec<serde_json::Value> = roots
            .iter()
            .map(|root| {
                serde_json::json!({
                    "path": root.path.display().to_string(),
                    "label": root.label,
                })
            })
            .collect();
        let files_json: Vec<serde_json::Value> = revision
            .roots
            .iter()
            .flat_map(|manifest| manifest.files.iter())
            .map(|file| {
                serde_json::json!({
                    "name": file.path,
                    "bytes": file.bytes,
                    "sha256": file.sha256,
                })
            })
            .collect();
        let payload = serde_json::json!({
            "snapshot": revision_id,
            "set": name,
            "revision": revision_id,
            "reason": revision.reason,
            "save_root": roots
                .first()
                .map(|root| root.path.display().to_string())
                .unwrap_or_default(),
            "roots": roots_json,
            "files": files_json,
        });
        super::super::saves_reconstruction::validate_save_write_with_plugins(
            &spec.plugins,
            game_root,
            "save materialization",
            &payload,
        )?;
    }
    let recency = SaveRecency::for_game(game_root);
    let mut restored = 0usize;
    for (position, root) in roots.iter().enumerate()
    {
        // A single-root revision cannot be swapped, so its label (for example
        // `imported` from a runtime snapshot) does not have to match the
        // session's root label.
        let (index, manifest) = if single_root
        {
            manifest_at(0)?
        }
        else if labels_complete
        {
            *by_label.get(root.label).ok_or_else(|| {
                AppError::Usage(format!(
                    "revision `{revision_id}` has no root labelled `{}`",
                    root.label
                ))
            })?
        }
        else
        {
            manifest_at(position)?
        };
        let legacy = directory.join("roots").join(index.to_string());
        let store = save_content_store(game_root);
        let restored_in_root = replace_root_from_sources_at(
            &recency,
            root.path,
            manifest,
            |file| {
                if store.has_object(&file.sha256)
                {
                    return store.object_path(&file.sha256);
                }
                // A revision written before the object store keeps its files under
                // roots/.
                return legacy.join(&file.path);
            },
            Some(revision.captured_unix.saturating_mul(1_000_000_000)),
        )?;
        restored = restored.saturating_add(restored_in_root);
    }
    return Ok(restored);
}
