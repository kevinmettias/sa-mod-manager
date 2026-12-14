//! Where operation records live under the state directory, and how they are written, read and listed.

use super::{log_warn, Path, PackageOperation, PathBuf, AppError, fs, write_text_atomic, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, has_extension_equal_to, state_directory, safe_name};

pub(super) fn write_operation(game_root: &Path, operation: &PackageOperation) -> Result<PathBuf, AppError>
{
    fs::create_dir_all(operations_root(game_root))?;
    let path = operation_path(game_root, &operation.id);
    let text = serde_json::to_string_pretty(operation)
        .map_err(|err| AppError::Tool(format!("serialize operation: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

pub(crate) fn read_operation(
    game_root: &Path,
    id: &str,
) -> Result<PackageOperation, AppError>
{
    let path = operation_path(game_root, id);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read operation {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid operation {}: {err}", path.display())));
}

/// Every readable operation, newest update first. A damaged record is skipped
/// with a warning so one bad file cannot hide the others.
pub(crate) fn list_operations(game_root: &Path) -> Vec<PackageOperation>
{
    let Ok(entries) = fs::read_dir(operations_root(game_root))
    else
    {
        return Vec::new();
    };
    let mut operations = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if !has_extension_equal_to(&path, "json")
        {
            continue;
        }
        let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        else
        {
            continue;
        };
        match serde_json::from_str::<PackageOperation>(&text)
        {
            Ok(operation) => operations.push(operation),
            Err(err) =>
            {
                log_warn!(
                    "skipping unreadable operation record {}: {err}",
                    path.display()
                );
            }
        }
    }
    operations.sort_by(|left, right| {
        right
            .updated_unix
            .cmp(&left.updated_unix)
            .then_with(|| right.id.cmp(&left.id))
    });
    return operations;
}

pub(super) fn operations_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("operations");
}

pub(super) fn operation_path(game_root: &Path, id: &str) -> PathBuf
{
    return operations_root(game_root).join(format!("{}.json", safe_name(id)));
}
