//! Save metadata and derived editing facade backed by package plugins.
//!
//! Metadata inspection goes through the package-declared `save_metadata`
//! plugin operation; derived editing goes through the `save_codec` plugin.
//! Both are the plugins of the game the save belongs to.

use super::sa_save::{SaveCodec, answer_bytes, answer_field};
use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::capabilities::{
    PluginOperation, PluginScope, require_operation_plugin, resolve_operation_plugin,
};
use crate::prelude::*;

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct SaveMetadata
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) slot: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) money: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) missions: Option<u32>,
    pub(crate) checksum_ok: bool,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct SaSaveInfo
{
    pub(crate) file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) slot: Option<u8>,
    pub(crate) bytes: usize,
    pub(crate) checksum_ok: bool,
    pub(crate) block_markers: usize,
    pub(crate) version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) money: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mission_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) on_mission_address: Option<u32>,
    pub(crate) confidence: Vec<String>,
}

#[cfg(test)]
pub(crate) use sa_mod_manager_gta_sa_save::sample_save_bytes;

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct SaSaveEditReport
{
    pub(crate) source: String,
    pub(crate) output: String,
    pub(crate) source_sha256: String,
    pub(crate) output_sha256: String,
    pub(crate) changes: Vec<String>,
}

pub(crate) struct SaSaveDocument
{
    codec: SaveCodec,
    source: PathBuf,
    original_sha256: String,
    original_name: String,
    original_money: i64,
    name: String,
    money: i64,
    bytes: Vec<u8>,
}

/// The save metadata plugin of one game.
pub(super) struct SaveMetadataReader
{
    plugin: ExternalPluginSpec,
}

impl SaveMetadataReader
{
    /// The reader of the game installed at `game_root`, or `None` when no
    /// package reads that game's save metadata.
    pub(super) fn for_game(game_root: &Path) -> Result<Option<Self>, AppError>
    {
        let scope = PluginScope::GameRoot(game_root);
        let plugin = resolve_operation_plugin(scope, PluginOperation::SaveMetadata)?;
        return Ok(plugin.map(|plugin| return Self { plugin }));
    }

    /// The metadata of a save whose checksum verifies, or `None` for any other
    /// file.
    pub(super) fn metadata(&self, path: &Path) -> Result<Option<SaveMetadata>, AppError>
    {
        let response = ask_metadata_plugin(&self.plugin, path, "inspect_save_metadata")?;
        return answer_field(&response, "metadata");
    }
}

fn ask_metadata_plugin(
    plugin: &ExternalPluginSpec,
    path: &Path,
    action: &str,
) -> Result<serde_json::Value, AppError>
{
    let install_root = crate::reporting::containing_directory(path);
    let relative = path
        .strip_prefix(install_root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let payload = serde_json::json!({
        "action": action,
        "path": relative,
        "file": path.to_string_lossy().to_string(),
        "file_name": file_name,
    });
    let response = CodecSet::invoke_plugin(
        plugin,
        install_root,
        PluginOperation::SaveMetadata.id(),
        &payload,
    )?;
    if let Some(error) = response.get("error").and_then(serde_json::Value::as_str)
    {
        return Err(AppError::Usage(error.to_string()));
    }
    return Ok(response);
}

/// Describe a save with the plugin of the game installed at `game`, or of the
/// game the file belongs to when none is named.
pub(crate) fn inspect_save_file(path: &Path, game: Option<&Path>) -> Result<SaSaveInfo, AppError>
{
    let plugin = require_operation_plugin(
        PluginScope::for_save(path, game),
        PluginOperation::SaveMetadata,
        "save metadata inspection",
    )?;
    let value = ask_metadata_plugin(&plugin, path, "inspect_save_file")?;
    return serde_json::from_value(value)
        .map_err(|err| return AppError::Usage(format!("save metadata plugin returned invalid data: {err}")));
}

/// Open a save for derived editing with the codec of the game installed at
/// `game`, or of the game the file belongs to when none is named.
pub(crate) fn open_save_document(
    path: &Path,
    game: Option<&Path>,
) -> Result<SaSaveDocument, AppError>
{
    return open_document_with(SaveCodec::for_save(path, game)?, path);
}

fn open_document_with(codec: SaveCodec, path: &Path) -> Result<SaSaveDocument, AppError>
{
    let bytes = fs::read(path)?;
    let source_sha256 = sha256_file(path)?;
    let label = path.display().to_string();
    let response = codec.invoke(serde_json::json!({
        "action": "open_document",
        "bytes_hex": CodecSet::encode_plugin_hex(&bytes),
        "label": label,
    }))?;
    let name: String = answer_field(&response, "name")?;
    let money = answer_field(&response, "money")?;
    return Ok(SaSaveDocument {
        codec,
        source: path.to_path_buf(),
        original_sha256: source_sha256,
        original_name: name.clone(),
        original_money: money,
        name,
        money,
        bytes,
    });
}

impl SaSaveDocument
{
    pub(crate) fn name(&self) -> &str
    {
        return self.name.as_str();
    }

    pub(crate) fn money(&self) -> i64
    {
        return self.money;
    }

    pub(crate) fn set_name(&mut self, name: &str) -> Result<(), AppError>
    {
        let response = self.codec.invoke(serde_json::json!({
            "action": "edit_document",
            "bytes_hex": CodecSet::encode_plugin_hex(&self.bytes),
            "label": self.source.display().to_string(),
            "name": name,
        }))?;
        self.apply_edit_response(response)
    }

    pub(crate) fn set_money(&mut self, money: i64) -> Result<(), AppError>
    {
        let response = self.codec.invoke(serde_json::json!({
            "action": "edit_document",
            "bytes_hex": CodecSet::encode_plugin_hex(&self.bytes),
            "label": self.source.display().to_string(),
            "money": money,
        }))?;
        self.apply_edit_response(response)
    }

    fn apply_edit_response(&mut self, response: serde_json::Value) -> Result<(), AppError>
    {
        let bytes = answer_bytes(&response)?;
        let name = answer_field(&response, "name")?;
        let money = answer_field(&response, "money")?;
        self.bytes = bytes;
        self.name = name;
        self.money = money;
        return Ok(());
    }

    fn changes(&self) -> Vec<String>
    {
        let mut changes = Vec::new();
        if self.name != self.original_name
        {
            changes.push(format!("name: {:?} -> {:?}", self.original_name, self.name));
        }
        if self.money != self.original_money
        {
            changes.push(format!("money: {} -> {}", self.original_money, self.money));
        }
        return changes;
    }

    pub(crate) fn write_derived(&self, output: &Path) -> Result<SaSaveEditReport, AppError>
    {
        let output = &std::path::absolute(output).unwrap_or_else(|_| return output.to_path_buf());
        if output.exists()
        {
            return Err(AppError::Usage(format!(
                "derived save output already exists: {}; refusing to overwrite it",
                output.display()
            )));
        }
        let parent = output.parent().ok_or_else(|| {
            return AppError::Usage(format!(
                "derived save output has no parent directory: {}",
                output.display()
            ));
        })?;
        if !parent.is_dir()
        {
            return Err(AppError::Usage(format!(
                "derived save output directory does not exist: {}",
                parent.display()
            )));
        }
        let source_canonical = fs::canonicalize(&self.source).unwrap_or_else(|_| self.source.clone());
        let output_canonical = fs::canonicalize(parent)
            .map(|parent| return parent.join(output.file_name().unwrap_or_default()))
            .map_err(|err| return AppError::Usage(format!("resolve derived save directory {}: {err}", parent.display())))?;
        if output_canonical == source_canonical
        {
            return Err(AppError::Usage(format!(
                "refusing to write a derived save over its source {}",
                self.source.display()
            )));
        }
        let changes = self.changes();
        if changes.is_empty()
        {
            return Err(AppError::Usage(
                "the derived save has no edits; nothing to write".to_string(),
            ));
        }
        sa_mod_manager_file_system::write_bytes_atomic(output, &self.bytes)
            .map_err(|err| return AppError::Io(err))?;
        let verified = (|| -> Result<(), AppError> {
            let reopened = open_document_with(self.codec.clone(), output)?;
            if reopened.name() != self.name() || reopened.money() != self.money()
            {
                return Err(AppError::Tool(format!(
                    "derived save {} did not preserve the edited fields",
                    output.display()
                )));
            }
            if sha256_file(&self.source)? != self.original_sha256
            {
                return Err(AppError::Tool(format!(
                    "source save {} changed while the derived save was written",
                    self.source.display()
                )));
            }
            return Ok(());
        })();
        if let Err(err) = verified
        {
            let _ = fs::remove_file(output);
            return Err(err);
        }
        return Ok(SaSaveEditReport {
            source: self.source.display().to_string(),
            output: output.display().to_string(),
            source_sha256: self.original_sha256.clone(),
            output_sha256: sha256_file(output)?,
            changes,
        });
    }
}

#[cfg(test)]
mod tests;
