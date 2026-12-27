//! The emulator context sidecar (`<state>.context.json`) recorded next to an emulator save state.

use super::{Serialize, Deserialize, Path, read_capped, MAX_CONTROL_FILE_BYTES, PathBuf, OsStr};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct EmulatorContext
{
    pub version: u32,
    pub core_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub core_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_sha256: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) modifications: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_sha256: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) persistent_saves: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) timing: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub determinism: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) host_extensions: Vec<String>,
}

pub(super) fn read_emulator_context(
    path: &Path,
    notes: &mut Vec<String>,
) -> Result<Option<EmulatorContext>, ()>
{
    let context_path = emulator_context_path(path);
    let Ok(text) = read_capped(&context_path, MAX_CONTROL_FILE_BYTES)
    else
    {
        return Ok(None);
    };
    let context: EmulatorContext = serde_json::from_str(&text).map_err(|err| {
        notes.push(format!(
            "emulator context {} is invalid: {err}",
            context_path.display()
        ));
    })?;
    if context.version != 1
    {
        notes.push(format!(
            "emulator context version {} is not supported",
            context.version
        ));
        return Err(());
    }
    if context.core_id.trim().is_empty()
    {
        notes.push("emulator context has no core id".to_string());
        return Err(());
    }
    notes.push(format!(
        "emulator context: core {}{}, system {}{}",
        context.core_id,
        context
            .core_version
            .as_deref()
            .map(|version| format!(" {version}"))
            .unwrap_or_default(),
        context.system.as_deref().unwrap_or("unknown"),
        context
            .determinism
            .as_deref()
            .map(|determinism| format!(", determinism {determinism}"))
            .unwrap_or_default()
    ));
    return Ok(Some(context));
}

pub(super) fn emulator_context_path(path: &Path) -> PathBuf
{
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("state");
    return path.with_file_name(format!("{name}.context.json"));
}
