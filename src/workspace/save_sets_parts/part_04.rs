
/// Link an external artifact (for example an Input Lab recording) to a save
/// revision. The artifact is hashed and its path recorded; the manager never
/// copies or moves it.
pub(crate) fn link_save_artifact(
    target: &SaveRevisionTarget<'_>,
    link: &SaveArtifactLink<'_>,
) -> Result<LinkedArtifact, AppError>
{
    let SaveRevisionTarget {
        game_root,
        set,
        revision_id,
    } = *target;
    let SaveArtifactLink {
        provider,
        format,
        path,
    } = *link;
    let provider = provider.trim().to_ascii_lowercase();
    let Some(descriptor) = super::capture_bridge::capture_provider_descriptor(&provider)
    else
    {
        return Err(AppError::Usage(format!(
            "unknown artifact provider `{provider}`; expected save-file, runtime, emulator, \
             input-lab or xvpe"
        )));
    };
    if !path.exists()
    {
        return Err(AppError::Usage(format!(
            "artifact path does not exist: {}",
            path.display()
        )));
    }
    let inspection = inspect_artifact(descriptor.kind, format, path)?;
    if !inspection.valid
    {
        return Err(AppError::Usage(format!(
            "{} artifact {} does not pass {} format validation: {}",
            descriptor.kind,
            path.display(),
            inspection.format.as_deref().unwrap_or("its declared"),
            inspection.notes.join("; ")
        )));
    }
    let sha256 = if path.is_dir()
    {
        hash_tree(path)?.tree_sha256
    }
    else
    {
        sha256_file(path)?
    };
    let artifact = LinkedArtifact {
        provider: descriptor.kind.to_string(),
        format: inspection.format,
        format_valid: Some(inspection.valid),
        format_notes: inspection.notes,
        emulator_context: inspection.emulator_context,
        path: fs::canonicalize(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .display()
            .to_string(),
        sha256,
    };
    let mut index = read_save_set_index(game_root, set)?;
    let Some(revision) = index
        .revisions
        .iter_mut()
        .find(|revision| revision.id == revision_id)
    else
    {
        return Err(AppError::Usage(format!(
            "save set `{set}` has no revision `{revision_id}`"
        )));
    };
    let stored = if let Some(existing) = revision.linked_artifacts.iter_mut().find(
        |existing| {
            existing.provider == artifact.provider
                && existing.path == artifact.path
                && existing.format == artifact.format
        },
    )
    {
        if existing.sha256 == artifact.sha256
        {
            return Ok(existing.clone());
        }
        // The artifact was re-recorded in place; keep one link with the new
        // content hash rather than refusing or duplicating it.
        existing.sha256 = artifact.sha256.clone();
        existing.format_valid = artifact.format_valid;
        existing.format_notes = artifact.format_notes.clone();
        existing.emulator_context = artifact.emulator_context.clone();
        existing.clone()
    }
    else
    {
        revision.linked_artifacts.push(artifact.clone());
        artifact.clone()
    };
    write_save_set_index(game_root, &index)?;
    let revision_path =
        revision_directory(game_root, set, revision_id).join("revision.json");
    if revision_path.is_file()
    {
        let Some(updated) = index
            .revisions
            .iter()
            .find(|revision| revision.id == revision_id)
            .cloned()
        else
        {
            return Err(AppError::Tool(format!(
                "save set `{set}` lost revision `{revision_id}` after the index was written"
            )));
        };
        let text = serde_json::to_string_pretty(&updated)
            .map_err(|err| AppError::Tool(format!("serialize revision: {err}")))?;
        write_text_atomic(&revision_path, &format!("{text}\n"))?;
    }
    return Ok(stored);
}

/// Detach a linked artifact from a revision. The artifact itself is untouched.
pub(crate) fn unlink_save_artifact(
    target: &SaveRevisionTarget<'_>,
    key: &SaveArtifactKey<'_>,
) -> Result<bool, AppError>
{
    let SaveRevisionTarget {
        game_root,
        set,
        revision_id,
    } = *target;
    let SaveArtifactKey { provider, path } = *key;
    let provider = provider.trim().to_ascii_lowercase();
    let canonical = fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string();
    let mut index = read_save_set_index(game_root, set)?;
    let Some(revision) = index
        .revisions
        .iter_mut()
        .find(|revision| revision.id == revision_id)
    else
    {
        return Err(AppError::Usage(format!(
            "save set `{set}` has no revision `{revision_id}`"
        )));
    };
    let before = revision.linked_artifacts.len();
    revision.linked_artifacts.retain(|artifact| {
        !(artifact.provider == provider && artifact.path == canonical)
    });
    if revision.linked_artifacts.len() == before
    {
        return Err(AppError::Usage(format!(
            "revision `{revision_id}` has no `{provider}` artifact at {}",
            path.display()
        )));
    }
    write_save_set_index(game_root, &index)?;
    let revision_path =
        revision_directory(game_root, set, revision_id).join("revision.json");
    if revision_path.is_file()
    {
        let Some(updated) = index
            .revisions
            .iter()
            .find(|revision| revision.id == revision_id)
            .cloned()
        else
        {
            return Err(AppError::Tool(format!(
                "save set `{set}` lost revision `{revision_id}` after the index was written"
            )));
        };
        let text = serde_json::to_string_pretty(&updated)
            .map_err(|err| AppError::Tool(format!("serialize revision: {err}")))?;
        write_text_atomic(&revision_path, &format!("{text}\n"))?;
    }
    return Ok(true);
}

/// A revision's manual label and tags; `clear` removes both.
pub(crate) struct RevisionLabel<'a>
{
    pub(crate) label: Option<&'a str>,
    pub(crate) tags: &'a [String],
    pub(crate) clear: bool,
}

pub(crate) fn label_save_revision(
    target: &SaveRevisionTarget<'_>,
    changes: &RevisionLabel<'_>,
) -> Result<SaveSetRevision, AppError>
{
    let SaveRevisionTarget {
        game_root,
        set,
        revision_id,
    } = *target;
    let RevisionLabel { label, tags, clear } = *changes;
    let mut index = read_save_set_index(game_root, set)?;
    let Some(revision) = index
        .revisions
        .iter_mut()
        .find(|revision| revision.id == revision_id)
    else
    {
        return Err(AppError::Usage(format!(
            "save set `{set}` has no revision `{revision_id}`"
        )));
    };
    if clear
    {
        revision.label = None;
        revision.tags.clear();
    }
    else
    {
        if let Some(label) = label.map(str::trim).filter(|label| !label.is_empty())
        {
            revision.label = Some(label.to_string());
        }
        for tag in tags.iter().map(|tag| tag.trim()).filter(|tag| !tag.is_empty())
        {
            if !revision.tags.iter().any(|existing| existing == tag)
            {
                revision.tags.push(tag.to_string());
            }
        }
    }
    let updated = revision.clone();
    write_save_set_index(game_root, &index)?;
    // Keep the per-revision copy in sync; the index remains the authority.
    let revision_path = revision_directory(game_root, set, revision_id).join("revision.json");
    if revision_path.is_file()
    {
        let text = serde_json::to_string_pretty(&updated)
            .map_err(|err| AppError::Tool(format!("serialize revision: {err}")))?;
        write_text_atomic(&revision_path, &format!("{text}\n"))?;
    }
    return Ok(updated);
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
    let Some(descriptor) = super::capture_bridge::capture_provider_descriptor(provider)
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
    let mut restored = 0usize;
    for (position, root) in roots.iter().enumerate()
    {
        // A single-root revision cannot be swapped, so its label (for example
        // `imported` from a runtime snapshot) does not have to match the
        // session's root label.
        let (index, manifest) = if single_root
        {
            (0, &revision.roots[0])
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
            (position, &revision.roots[position])
        };
        let legacy = directory.join("roots").join(index.to_string());
        let store = save_content_store(game_root);
        restored += replace_root_from_sources(root.path, manifest, |file| {
            if store.has_object(&file.sha256)
            {
                return store.object_path(&file.sha256);
            }
            // A revision written before the object store keeps its files under
            // roots/.
            return legacy.join(&file.path);
        })?;
    }
    return Ok(restored);
}

/// One changed save between two revisions.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveFileChange
{
    pub(crate) path: String,
    pub(crate) from_sha256: String,
    pub(crate) to_sha256: String,
    pub(crate) from_bytes: u64,
    pub(crate) to_bytes: u64,
}

/// Per-root changes between two revisions of one set.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveRootDiff
{
    pub(crate) label: String,
    pub(crate) added: Vec<SaveFileManifest>,
    pub(crate) removed: Vec<SaveFileManifest>,
    pub(crate) changed: Vec<SaveFileChange>,
    pub(crate) unchanged: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct SaveDiffCounts
{
    pub(crate) added: usize,
    pub(crate) removed: usize,
    pub(crate) changed: usize,
    pub(crate) unchanged: usize,
}

/// What changed between two save revisions. Purely manifest-based: it does not
/// read save files or objects, and it works for imported runtime snapshots.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSetDiff
{
    pub(crate) save_set: String,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) roots: Vec<SaveRootDiff>,
    /// Semantic save metadata from each side, when both are GTA SA saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) from_save: Option<SaveMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) to_save: Option<SaveMetadata>,
    #[serde(flatten)]
    pub(crate) files: SaveDiffCounts,
}

/// Pair the roots of two revisions by label when both sides have complete,
/// unique labels; otherwise fall back to position. This mirrors materialize so
/// a reordered capture is compared against the matching root, not its index.
fn revision_root_pairs<'revision>(
    left: &'revision SaveSetRevision,
    right: &'revision SaveSetRevision,
) -> Result<Vec<(&'revision SaveRootManifest, &'revision SaveRootManifest)>, AppError>
{
    if left.roots.len() != right.roots.len()
    {
        return Err(AppError::Usage(format!(
            "revisions have different root counts ({} and {}); they cannot be compared",
            left.roots.len(),
            right.roots.len()
        )));
    }
    let labelled = |revision: &'revision SaveSetRevision| {
        let mut by_label = BTreeMap::new();
        for manifest in &revision.roots
        {
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if manifest.label.trim().is_empty()
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                || by_label.insert(manifest.label.as_str(), manifest).is_some()
            {
                return None;
            }
        }
        return Some(by_label);
    };
    if let (Some(left_labels), Some(right_labels)) = (labelled(left), labelled(right))
        && left_labels.keys().eq(right_labels.keys())
    {
        return Ok(left_labels
            .keys()
            .map(|label| (left_labels[label], right_labels[label]))
            .collect());
    }
    return Ok(left.roots.iter().zip(right.roots.iter()).collect());
}
