//! Reading and writing a set's index and metadata files, listing sets and finding a revision in an index.

use super::{Path, safe_name, SaveSetIndex, AppError, index_path, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, fs, write_text_atomic, SaveSetMeta, meta_path, SaveSetSummary, save_sets_root, SaveSetRevision};

pub(crate) fn read_save_set_index(
    game_root: &Path,
    name: &str,
) -> Result<SaveSetIndex, AppError>
{
    let path = index_path(game_root, name);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read save-set index {}", path.display()))?;
    let mut index: SaveSetIndex = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid save-set index {}: {err}", path.display()))
    })?;
    if !is_same_set_folder(&index.name, name)
    {
        index.name = name.to_string();
    }
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for revision in &index.revisions
    {
        if !seen.insert(revision.id.as_str())
        {
            return Err(AppError::Usage(format!(
                "invalid save-set index {}: revision `{}` is declared more than once",
                path.display(),
                revision.id
            )));
        }
        let mut labels: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for root in &revision.roots
        {
            if !labels.insert(root.label.as_str())
            {
                return Err(AppError::Usage(format!(
                    "invalid save-set index {}: revision `{}` declares root label `{}` more than once",
                    path.display(),
                    revision.id,
                    root.label
                )));
            }
            let mut file_paths: std::collections::BTreeSet<&str> =
                std::collections::BTreeSet::new();
            for file in &root.files
            {
                if !file_paths.insert(file.path.as_str())
                {
                    return Err(AppError::Usage(format!(
                        "invalid save-set index {}: revision `{}` root `{}` declares file `{}` more than once",
                        path.display(),
                        revision.id,
                        root.label,
                        file.path
                    )));
                }
            }
        }
        let mut artifacts: std::collections::BTreeSet<(&str, &str, Option<&str>)> =
            std::collections::BTreeSet::new();
        for artifact in &revision.linked_artifacts
        {
            if !artifacts.insert((
                artifact.provider.as_str(),
                artifact.path.as_str(),
                artifact.format.as_deref(),
            ))
            {
                return Err(AppError::Usage(format!(
                    "invalid save-set index {}: revision `{}` links artifact `{}` of provider `{}` more than once",
                    path.display(),
                    revision.id,
                    artifact.path,
                    artifact.provider
                )));
            }
        }
    }
    return Ok(index);
}

pub(crate) fn write_save_set_index(
    game_root: &Path,
    index: &SaveSetIndex,
) -> Result<(), AppError>
{
    let path = index_path(game_root, &index.name);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(index)
        .map_err(|err| AppError::Tool(format!("serialize save-set index: {err}")))?;
    return write_text_atomic(&path, &format!("{text}\n"));
}

pub(super) fn write_meta(game_root: &Path, meta: &SaveSetMeta) -> Result<(), AppError>
{
    let path = meta_path(game_root, &meta.name);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(meta)
        .map_err(|err| AppError::Tool(format!("serialize save-set metadata: {err}")))?;
    return write_text_atomic(&path, &format!("{text}\n"));
}

pub(crate) fn is_save_set_present(game_root: &Path, name: &str) -> bool
{
    return index_path(game_root, name).is_file();
}

pub(crate) fn list_save_sets(
    game_root: &Path,
) -> Result<Vec<SaveSetSummary>, AppError>
{
    let root = save_sets_root(game_root);
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut sets = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_dir()
        {
            continue;
        }
        let index_path = path.join("index.json");
        let Ok(text) = read_capped(&index_path, MAX_CONTROL_FILE_BYTES) else {
            continue;
        };
        let Ok(mut index) = serde_json::from_str::<SaveSetIndex>(&text) else {
            continue;
        };
        if let Some(name) = path.file_name().and_then(|name| return name.to_str())
            && !is_same_set_folder(&index.name, name)
        {
            index.name = name.to_string();
        }
        let meta = read_meta(game_root, &index.name).ok();
        sets.push(SaveSetSummary {
            name: index.name.clone(),
            description: meta.and_then(|meta| meta.description),
            revisions: index.revisions.len(),
            active: index.active.clone(),
            updated_unix: index
                .revisions
                .last()
                .map(|revision| revision.captured_unix)
                .unwrap_or(0),
        });
    }
    sets.sort_by(|left, right| left.name.cmp(&right.name));
    return Ok(sets);
}

pub(super) fn read_meta(game_root: &Path, name: &str) -> Result<SaveSetMeta, AppError>
{
    let path = meta_path(game_root, name);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read save-set metadata {}", path.display()))?;
    let mut meta: SaveSetMeta = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid save-set metadata: {err}")))?;
    if !is_same_set_folder(&meta.name, name)
    {
        meta.name = name.to_string();
    }
    return Ok(meta);
}

/// Whether a set that calls itself `stored` lies in the folder of `name`. One
/// whose folder was renamed goes by the new name: by the old one it would be
/// written back to a folder of its own.
fn is_same_set_folder(stored: &str, name: &str) -> bool
{
    return safe_name(stored).eq_ignore_ascii_case(&safe_name(name));
}

pub(crate) fn find_revision<'a>(
    index: &'a SaveSetIndex,
    revision: Option<&str>,
) -> Option<&'a SaveSetRevision>
{
    let id = match revision
    {
        Some(id) => id,
        None => index.active.as_deref()?,
    };
    return index.revisions.iter().find(|entry| entry.id == id);
}

pub(super) fn read_summary(game_root: &Path, name: &str) -> Result<SaveSetSummary, AppError>
{
    let index = read_save_set_index(game_root, name)?;
    let meta = read_meta(game_root, name)?;
    return Ok(SaveSetSummary {
        name: index.name,
        description: meta.description,
        revisions: index.revisions.len(),
        active: index.active,
        updated_unix: meta.updated_unix,
    });
}
