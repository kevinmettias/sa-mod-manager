//! Linking and unlinking external artifacts (recordings, machine states) on a revision without copying them.

use super::{Path, SaveRevisionTarget, LinkedArtifact, AppError, inspect_artifact, hash_tree, sha256_file, fs, read_save_set_index, SetLock, write_save_set_index, revision_directory, write_text_atomic};

/// An external artifact to link: its provider, optional format, and path.
pub struct SaveArtifactLink<'a>
{
    pub provider: &'a str,
    pub format: Option<&'a str>,
    pub path: &'a Path,
}

/// An artifact already linked to a revision, named by its provider and path.
pub struct SaveArtifactKey<'a>
{
    pub provider: &'a str,
    pub path: &'a Path,
}

/// Link an external artifact (for example an Input Lab recording) to a save
/// revision. The artifact is hashed and its path recorded; the manager never
/// copies or moves it.
pub fn link_save_artifact(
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
    let Some(descriptor) = super::super::capture_bridge::capture_provider_descriptor(&provider)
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
    let _changing = SetLock::wait_for(game_root, set)?;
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
pub fn unlink_save_artifact(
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
    let _changing = SetLock::wait_for(game_root, set)?;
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
