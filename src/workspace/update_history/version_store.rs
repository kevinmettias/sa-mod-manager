//! Where a mod's captured versions live on disk, and reading, writing and listing their index.

use super::{Path, ModVersionIndex, AppError, fs, write_text_atomic, ModVersionEntry, PathBuf, state_directory, safe_name, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES};

pub(super) fn write_index(game_root: &Path, index: &ModVersionIndex) -> Result<(), AppError>
{
    let path = index_path(game_root, &index.mod_id);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(index)
        .map_err(|err| AppError::Tool(format!("serialize version index: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(());
}

pub(crate) fn list_mod_versions(
    game_root: &Path,
    mod_id: &str,
) -> Result<Vec<ModVersionEntry>, AppError>
{
    return Ok(read_index(game_root, mod_id)?.entries);
}

pub(super) fn library_root(game_root: &Path, mod_id: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("library")
        .join(safe_name(mod_id));
}

pub(super) fn versions_root(game_root: &Path, mod_id: &str) -> PathBuf
{
    return library_root(game_root, mod_id).join("versions");
}

pub(super) fn index_path(game_root: &Path, mod_id: &str) -> PathBuf
{
    return versions_root(game_root, mod_id).join("index.json");
}

pub(super) fn read_index(game_root: &Path, mod_id: &str) -> Result<ModVersionIndex, AppError>
{
    let path = index_path(game_root, mod_id);
    if !path.is_file()
    {
        return Ok(ModVersionIndex {
            version: 1,
            mod_id: mod_id.to_string(),
            entries: Vec::new(),
        });
    }
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read version index {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid version index {}: {err}", path.display())));
}
