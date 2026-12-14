//! Re-baselining a local package's recorded counts and fingerprints after a deploy.

use crate::prelude::{AppError, state_directory, unix_now, write_text_atomic};
use std::fs;
use std::path::Path;
use super::{folder_file_totals, folder_fingerprints};

/// Re-baseline one local package after a deploy: counts, bytes and fingerprints
/// now describe the current working folder, so the next `dev-status` diff shows
/// only changes made after this point.
pub(crate) fn refresh_local_package(game_root: &Path, package_id: &str) -> Result<(), AppError>
{
    let manifest_path = state_directory(game_root)
        .join("local-packages")
        .join(package_id)
        .join("manifest.json");
    let text = fs::read_to_string(&manifest_path).map_err(|err| {
        AppError::Tool(format!(
            "read local package manifest {}: {err}",
            manifest_path.display()
        ))
    })?;
    let mut manifest: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid local package manifest: {err}")))?;
    let Some(source) = manifest
        .get("source")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
    else
    {
        return Err(AppError::Usage(format!(
            "local package {package_id} has no source folder"
        )));
    };
    let source_path = Path::new(&source);
    if !source_path.is_dir()
    {
        return Err(AppError::Usage(format!(
            "local package {package_id} source is missing: {source}"
        )));
    }
    let totals = folder_file_totals(source_path);
    let files = totals.files;
    let bytes = totals.bytes;
    let Some(object) = manifest.as_object_mut() else
    {
        return Err(AppError::Usage(
            "local package manifest is not an object".to_string(),
        ));
    };
    object.insert("files".to_string(), serde_json::json!(files));
    object.insert("bytes".to_string(), serde_json::json!(bytes));
    object.insert(
        "fingerprints".to_string(),
        serde_json::json!(folder_fingerprints(source_path)),
    );
    object.insert("refreshed_unix".to_string(), serde_json::json!(unix_now()));
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize local package manifest: {err}")))?;
    write_text_atomic(&manifest_path, &format!("{text}\n"))?;
    return Ok(());
}
