//! Listing trash batches with their manifests and on-disk sizes.

use super::{Path, TrashBatch, AppError, trash_root, fs, TrashManifest, collect_files_recursive};

pub(crate) fn list_trash(game_root: &Path) -> Result<Vec<TrashBatch>, AppError>
{
    let root = trash_root(game_root);
    let mut batches = Vec::new();
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(batches);
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if !path.is_dir()
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let manifest = fs::read_to_string(path.join("manifest.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<TrashManifest>(&text).ok());
        let Some(manifest) = manifest else {
            batches.push(TrashBatch {
                name,
                path: path.display().to_string(),
                created_unix: 0,
                in_progress: true,
                entries: Vec::new(),
                bytes: 0,
                error: Some("trash manifest is missing or invalid".to_string()),
            });
            continue;
        };
        let bytes = manifest
            .entries
            .iter()
            .map(|entry| path_size(&path.join(&entry.trashed)))
            .sum();
        batches.push(TrashBatch {
            name,
            path: path.display().to_string(),
            created_unix: manifest.created_unix,
            in_progress: manifest.in_progress,
            entries: manifest.entries,
            bytes,
            error: None,
        });
    }
    batches.sort_by_key(|batch| std::cmp::Reverse(batch.created_unix));
    return Ok(batches);
}

pub(super) fn path_size(path: &Path) -> u64
{
    return if path.is_file() {
        fs::metadata(path).map(|metadata| metadata.len()).unwrap_or(0)
    } else {
        collect_files_recursive(path)
            .map(|files| {
                files
                    .iter()
                    .filter_map(|file| fs::metadata(file).ok())
                    .map(|metadata| metadata.len())
                    .sum()
            })
            .unwrap_or(0)
    };
}
