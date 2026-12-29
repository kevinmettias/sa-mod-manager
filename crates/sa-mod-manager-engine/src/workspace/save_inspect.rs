//! Save metadata and derived editing facade backed by package plugins.
//!
//! What a save says about itself (its facts) and which of its fields can be
//! edited are the plugin's to name.
//!
//! Metadata inspection goes through the package-declared `save_metadata`
//! plugin operation; derived editing goes through the `save_codec` plugin.
//! Both are the plugins of the game the save belongs to.

use super::plugin_saves::{SaveCodec, answer_bytes, answer_field};
use super::save_editing::change_plan::{Consent, check_edited_save, require_agreement};
use super::save_editing::route::load_route;
use super::save_facts::{SaveFacts, shown};
use super::save_write::edit_log::note_copy;
use super::save_write::edit_reason;
use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::capabilities::progress::ChangeFinding;
use crate::capabilities::save_sheet::SaveSheet;
use crate::capabilities::{
    PluginOperation, PluginScope, require_operation_plugin, resolve_operation_plugin,
};
use crate::prelude::*;

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct SaveMetadata
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub checksum_ok: bool,
    /// What else the plugin says about the save.
    #[serde(flatten)]
    pub facts: SaveFacts,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct SaveInfo
{
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
    pub bytes: usize,
    pub checksum_ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_name: Option<String>,
    pub confidence: Vec<String>,
    /// What else the plugin says about the save.
    #[serde(flatten)]
    pub facts: SaveFacts,
}

#[cfg(test)]
pub(crate) use sa_mod_manager_gta_sa_save::{sample_save_bytes, sample_save_completed};

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct DerivedSaveReport
{
    pub source: String,
    pub output: String,
    pub source_sha256: String,
    pub output_sha256: String,
    pub changes: Vec<String>,
    /// What stood against the edits, and was agreed to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<ChangeFinding>,
}

pub struct SaveDocument
{
    codec: SaveCodec,
    source: PathBuf,
    original_sha256: String,
    /// The fields the codec offers for editing, as the source has them.
    original: SaveFields,
    fields: SaveFields,
    bytes: Vec<u8>,
}

/// The fields of a save its codec offers for editing, by name.
type SaveFields = BTreeMap<String, serde_json::Value>;

/// The fields in a codec's answer: everything beside the save's bytes.
fn answered_fields(response: &serde_json::Value) -> SaveFields
{
    return response
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, value)| return *name != "bytes_hex" && (value.is_string() || value.is_number() || value.is_boolean()))
        .map(|(name, value)| return (name.clone(), value.clone()))
        .collect();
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
pub fn inspect_save_file(path: &Path, game: Option<&Path>) -> Result<SaveInfo, AppError>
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
pub fn open_save_document(
    path: &Path,
    game: Option<&Path>,
) -> Result<SaveDocument, AppError>
{
    return open_document_with(SaveCodec::for_save(path, game)?, path);
}

fn open_document_with(codec: SaveCodec, path: &Path) -> Result<SaveDocument, AppError>
{
    let bytes = fs::read(path)?;
    let source_sha256 = sha256_file(path)?;
    let label = path.display().to_string();
    let response = codec.invoke(serde_json::json!({
        "action": "open_document",
        "bytes_hex": CodecSet::encode_plugin_hex(&bytes),
        "label": label,
    }))?;
    let fields = answered_fields(&response);
    return Ok(SaveDocument {
        codec,
        source: path.to_path_buf(),
        original_sha256: source_sha256,
        original: fields.clone(),
        fields,
        bytes,
    });
}

impl SaveDocument
{
    #[cfg(test)]
    pub fn field(&self, name: &str) -> Option<&serde_json::Value>
    {
        return self.fields.get(name);
    }

    /// Give the field `name` a new value. The codec decides what the save has
    /// and what fits, and refuses anything else.
    pub fn set(&mut self, name: &str, value: serde_json::Value) -> Result<(), AppError>
    {
        if !self.fields.contains_key(name)
        {
            let known: Vec<&str> = self.fields.keys().map(String::as_str).collect();
            return Err(AppError::Usage(format!(
                "this save has no field `{name}` to edit here, only {}; `saves patch --set` edits every field `saves layout` lists",
                known.join(", ")
            )));
        }
        let mut request = serde_json::json!({
            "action": "edit_document",
            "bytes_hex": CodecSet::encode_plugin_hex(&self.bytes),
            "label": self.source.display().to_string(),
        });
        if let Some(object) = request.as_object_mut()
        {
            object.insert(name.to_string(), value.clone());
        }
        let response = self.codec.invoke(request)?;
        let fields = answered_fields(&response);
        // A codec leaves out a value it cannot read, such as text for a number.
        if fields.get(name) != Some(&value) && fields.get(name) == self.fields.get(name)
        {
            return Err(AppError::Usage(format!("`{}` is no value for `{name}`; nothing was written", shown(&value))));
        }
        self.bytes = answer_bytes(&response)?;
        self.fields = fields;
        return Ok(());
    }

    /// The value of the field `name`, for a value typed on the command line:
    /// text stays text where the save holds text.
    pub fn typed_value(&self, name: &str, text: &str) -> serde_json::Value
    {
        if self.fields.get(name).is_some_and(serde_json::Value::is_string)
        {
            return serde_json::Value::String(text.to_string());
        }
        return serde_json::from_str(text).unwrap_or_else(|_| return serde_json::Value::String(text.to_string()));
    }

    pub fn changes(&self) -> Vec<String>
    {
        return self
            .fields
            .iter()
            .filter(|(name, value)| return self.original.get(*name) != Some(*value))
            .map(|(name, value)| {
                let before = self.original.get(name).map_or_else(String::new, shown);
                return format!("{name}: {before} -> {}", shown(value));
            })
            .collect();
    }

    /// What stands against the edits in the save's own game.
    pub fn findings(&self) -> Result<Vec<ChangeFinding>, AppError>
    {
        let original = fs::read(&self.source)?;
        let route = load_route(&self.source, &original, self.codec.game_folder())?;
        return check_edited_save(route.as_ref(), &original, &self.bytes);
    }

    pub fn write_derived(&self, output: &Path, consent: &Consent) -> Result<DerivedSaveReport, AppError>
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
        let findings = self.findings()?;
        require_agreement(&findings, consent)?;
        sa_mod_manager_file_system::write_bytes_atomic(output, &self.bytes)
            .map_err(|err| return AppError::Io(err))?;
        let verified = (|| -> Result<(), AppError> {
            let reopened = open_document_with(self.codec.clone(), output)?;
            if reopened.fields != self.fields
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
        let reason = edit_reason(&SaveSheet::default(), changes.iter().map(|change| return change.split(':').next().unwrap_or(change)));
        note_copy(&self.source, self.original_sha256.clone(), output, &self.bytes, &reason);
        return Ok(DerivedSaveReport {
            source: self.source.display().to_string(),
            output: output.display().to_string(),
            source_sha256: self.original_sha256.clone(),
            output_sha256: sha256_file(output)?,
            changes,
            findings,
        });
    }
}

#[cfg(test)]
mod tests;
