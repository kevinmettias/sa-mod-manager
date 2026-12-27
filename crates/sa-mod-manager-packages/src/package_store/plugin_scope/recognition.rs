//! Asking a plugin whether it reads a file, through the read-only actions its
//! operation already has.

use crate::adapter_codecs::CodecSet;
use crate::package_store::ExternalPluginSpec;
use crate::plugin_operations::PluginOperation;
use crate::prelude::*;

/// A plugin's answer about one file.
pub(super) enum Recognition
{
    Accepted,
    Refused(String),
    /// The operation has no question about a file.
    NotAsked,
}

/// Whether an answer says the plugin read the file.
type IsAccepted = fn(&serde_json::Value) -> bool;

pub(super) fn recognise(
    plugin: &ExternalPluginSpec,
    operation: PluginOperation,
    path: &Path,
) -> Recognition
{
    let folder = sa_mod_manager_foundation::names::containing_directory(path);
    let (payload, is_accepted) = match question(operation, path, folder)
    {
        Ok(Some(question)) => question,
        Ok(None) => return Recognition::NotAsked,
        Err(error) => return Recognition::Refused(error.to_string()),
    };
    let response = match CodecSet::invoke_plugin(plugin, folder, operation.id(), &payload)
    {
        Ok(response) => response,
        Err(error) => return Recognition::Refused(error.to_string()),
    };
    if let Some(reason) = response.get("error").and_then(serde_json::Value::as_str)
    {
        return Recognition::Refused(reason.to_string());
    }
    if is_accepted(&response)
    {
        return Recognition::Accepted;
    }
    return Recognition::Refused("the plugin does not recognise the file".to_string());
}

/// The request to send for a file, and how its answer shows the file was read.
fn question(
    operation: PluginOperation,
    path: &Path,
    folder: &Path,
) -> Result<Option<(serde_json::Value, IsAccepted)>, AppError>
{
    let name = path
        .file_name()
        .map(|name| return name.to_string_lossy().to_string())
        .unwrap_or_default();
    return Ok(match operation
    {
        // The metadata action answers `null` for bytes it cannot vouch for,
        // while the inspection action describes any file it is given.
        PluginOperation::SaveMetadata => Some((
            serde_json::json!({
                "action": "inspect_save_metadata",
                "path": name,
                "file": path.to_string_lossy(),
                "file_name": name,
            }),
            |answer| return answer.get("metadata").is_some_and(serde_json::Value::is_object),
        )),
        PluginOperation::SaveCodec =>
        {
            let bytes = fs::read(path)
                .with_context(|| return format!("read save file {}", path.display()))?;
            Some((
                serde_json::json!({
                    "action": "parse_save",
                    "bytes_hex": CodecSet::encode_plugin_hex(&bytes),
                }),
                |answer| return answer.get("blocks").is_some_and(serde_json::Value::is_array),
            ))
        }
        PluginOperation::SaveRecency => Some((
            serde_json::json!({ "name": name, "path": name }),
            |answer| {
                return answer.get("is_save_name").and_then(serde_json::Value::as_bool)
                    == Some(true);
            },
        )),
        // Any answer without `error` lists the entries of an archive the plugin read.
        PluginOperation::ArchiveFormat => Some((
            serde_json::json!({
                "action": "verify",
                "root": slash_path(folder),
                "path": slash_path(path),
            }),
            |answer| return answer.get("entries").is_some_and(serde_json::Value::is_array),
        )),
        _ => None,
    });
}

fn slash_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}
