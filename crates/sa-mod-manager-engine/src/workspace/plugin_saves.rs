//! Saves read by the save codec of a package's plugin: parsing, fields, presets
//! and edited copies.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::{ExternalPluginSpec, PackageSet};
use crate::capabilities::{PluginOperation, PluginScope, operation_plugins, require_operation_plugin};
use crate::prelude::*;
use super::save_facts::SaveFacts;
use crate::capabilities::progress::ChangeFinding;
use crate::capabilities::save_layout::{FittedPreset, PresetText, WantedValue, plain_number};
use crate::capabilities::save_sheet::sheet_of_package;
use super::save_editing::change_plan::{ChangePlan, ChangeRequest, Consent, check_edited_save, require_agreement};
use super::save_editing::codec_edit::{SettledEdit, settle_codec_edit};
use super::save_editing::edit::{AppliedLayout, LayoutEditChange, LayoutEditReport, LayoutPatchOptions};
use super::save_editing::route::load_route;
use super::save_write::{OpenedSave, edit_reason, damaged_save_error, refuse_existing, refuse_save_in_play};
use std::borrow::Cow;
use std::sync::OnceLock;

#[cfg(test)]
pub(crate) use sa_mod_manager_gta_sa_save::sample_save_for_editing;
#[cfg(test)]
use sa_mod_manager_gta_sa_save::sample_save_with_districts;

#[cfg(test)]
mod layout_parity_tests;

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct SaveBlock
{
    pub number: usize,
    pub name: String,
    pub payload_offset: usize,
    pub length: usize,
    #[serde(default)]
    pub gap_after: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum FieldKind
{
    U8,
    U16,
    U32,
    I32,
    F32,
    Bool,
    Text,
    /// Some bits of a byte as a number: the first of them, and how many.
    Bits(u8, u8),
}

impl FieldKind
{
    fn named(name: &str) -> Option<Self>
    {
        return Some(match name
        {
            "U8" => Self::U8,
            "U16" => Self::U16,
            "U32" => Self::U32,
            "I32" => Self::I32,
            "F32" => Self::F32,
            "Bool" => Self::Bool,
            "Text" => Self::Text,
            _ =>
            {
                let (first, count) = name.strip_prefix("Bits(")?.strip_suffix(')')?.split_once(", ")?;
                Self::Bits(first.parse().ok()?, count.parse().ok()?)
            }
        });
    }

    /// The largest number that so many bits hold.
    #[must_use]
    pub fn largest_of_bits(count: u8) -> u8
    {
        return u8::MAX.checked_shr(u32::from(8u8.saturating_sub(count))).unwrap_or(0);
    }

    /// How many bytes a value takes; none for a text, whose field has a length.
    pub fn size(self) -> Option<usize>
    {
        return match self
        {
            Self::U8 | Self::Bool | Self::Bits(..) => Some(1),
            Self::U16 => Some(2),
            Self::U32 | Self::I32 | Self::F32 => Some(4),
            Self::Text => None,
        };
    }
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct ResolvedField
{
    pub address: String,
    pub block: usize,
    pub offset: usize,
    pub kind: FieldKind,
    pub text_len: usize,
}

impl ResolvedField
{
    /// How many bytes it takes.
    fn length(&self) -> usize
    {
        return self.kind.size().unwrap_or(self.text_len);
    }

    pub fn read(&self, bytes: &[u8]) -> Option<String>
    {
        let u32_at = |offset: usize| -> Option<u32> {
            return Some(u32::from_le_bytes(
                bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
            ));
        };
        return match self.kind
        {
            FieldKind::U8 => bytes.get(self.offset).map(|value| value.to_string()),
            FieldKind::Bits(first, count) =>
            {
                let bits = bytes.get(self.offset)?.checked_shr(u32::from(first)).unwrap_or(0);
                Some((bits & FieldKind::largest_of_bits(count)).to_string())
            }
            FieldKind::U16 =>
            {
                let raw = bytes.get(self.offset..self.offset.checked_add(2)?)?;
                Some(u16::from_le_bytes(raw.try_into().ok()?).to_string())
            }
            FieldKind::U32 => u32_at(self.offset).map(|value| value.to_string()),
            FieldKind::I32 => u32_at(self.offset).map(|value| (value as i32).to_string()),
            FieldKind::F32 =>
            {
                u32_at(self.offset).map(|value| f32::from_bits(value).to_string())
            }
            FieldKind::Bool =>
            {
                bytes.get(self.offset).map(|value| (*value != 0).to_string())
            }
            FieldKind::Text =>
            {
                let raw = bytes.get(
                    self.offset
                        ..self.offset.checked_add(self.text_len).unwrap_or(self.offset),
                )?;
                let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
                Some(String::from_utf8_lossy(raw.get(..end)?).trim().to_string())
            }
        };
    }
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct FieldEntry
{
    pub address: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct PresetInfo
{
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct CopyReport
{
    pub source: String,
    pub source_sha256: String,
    pub target: String,
    pub target_sha256: String,
    pub output: String,
    pub output_sha256: String,
    pub checksum_ok: bool,
    pub copied: Vec<String>,
    /// What stood against the copy, and was agreed to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<ChangeFinding>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct EditChange
{
    pub address: String,
    pub old: String,
    pub new: String,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct EditReport
{
    pub source: String,
    pub source_sha256: String,
    pub output: String,
    pub output_sha256: String,
    pub backup: Option<String>,
    pub backup_sha256: Option<String>,
    pub checksum_ok: bool,
    pub changes: Vec<EditChange>,
    /// What stood against the change, and was agreed to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<ChangeFinding>,
    pub notes: Vec<String>,
    /// The edited save in its save set, when that is where it went.
    #[serde(skip)]
    pub in_set: Option<super::SetSave>,
}

/// Everything a codec reads out of a save.
#[derive(Clone, Debug, Default, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SaveDump
{
    pub size: usize,
    pub checksum_ok: bool,
    pub blocks: Vec<SaveBlock>,
    pub notes: Vec<String>,
    /// The sections the codec names, each with its values.
    #[serde(flatten)]
    pub sections: SaveFacts,
}

/// What the packages are asked for when no save codec answers.
const CODEC_FEATURE: &str = "the save codec plugin";

/// The save codec of the game a save belongs to. Every later question about a
/// save goes to the codec that read it.
#[derive(Clone, Debug)]
pub struct SaveCodec
{
    plugin: ExternalPluginSpec,
    /// The folder of the game it was chosen for, when one was named.
    game: Option<PathBuf>,
}

impl SaveCodec
{
    /// The codec for `save`: the one of the game installed at `game`, or of
    /// the game the file belongs to when none is named.
    pub fn for_save(save: &Path, game: Option<&Path>) -> Result<Self, AppError>
    {
        let scope = PluginScope::for_save(save, game);
        return Ok(Self {
            plugin: require_operation_plugin(scope, PluginOperation::SaveCodec, CODEC_FEATURE)?,
            game: game.map(Path::to_path_buf),
        });
    }

    /// The one codec that reads both saves. Two saves read by different codecs
    /// have no fields in common to compare or copy.
    pub fn for_both_saves(
        left: &Path,
        right: &Path,
        game: Option<&Path>,
    ) -> Result<Self, AppError>
    {
        let codec = Self::for_save(left, game)?;
        let other = Self::for_save(right, game)?;
        if codec.plugin != other.plugin
        {
            return Err(AppError::Usage(format!(
                "{} is read by save codec `{}` and {} by `{}`; both saves must belong to one game",
                left.display(),
                codec.plugin.id,
                right.display(),
                other.plugin.id
            )));
        }
        return Ok(codec);
    }

    /// The codecs of `packages`, each with the package that brings it, to ask
    /// about themselves with no save at hand.
    pub fn of_packages(packages: &PackageSet) -> Vec<(String, Self)>
    {
        return operation_plugins(packages, PluginOperation::SaveCodec)
            .into_iter()
            .map(|(package, plugin)| return (package, Self { plugin, game: None }))
            .collect();
    }

    /// The folder of the game it was chosen for, when one was named.
    pub fn game_folder(&self) -> Option<&Path>
    {
        return self.game.as_deref();
    }

    /// The answer of an edit, held to what the package says of the save.
    fn settle(&self, save: &Path, original: &[u8], edited: Vec<u8>) -> Result<SettledEdit, AppError>
    {
        return match load_route(save, original, self.game.as_deref())?
        {
            Some(route) => settle_codec_edit(&route, original, edited),
            None => Ok(SettledEdit::as_edited(edited)),
        };
    }

    /// The edits this codec offers by name.
    pub fn presets(&self) -> Result<Vec<PresetInfo>, AppError>
    {
        let response = self.invoke(serde_json::json!({ "action": "preset_list" }))?;
        return answer_field(&response, "presets");
    }

    /// Refuse a save that is damaged already.
    pub(super) fn require_whole(&self, opened: &OpenedSave<'_>) -> Result<(), AppError>
    {
        let (is_sound, _) = self.checksum(opened.bytes)?;
        return if is_sound { Ok(()) } else { Err(damaged_save_error(opened.path)) };
    }

    /// The save with these edits, as the codec alone makes it: held neither against the
    /// package nor against itself. [`apply_codec_edits`] does that.
    pub(super) fn edited(&self, opened: &OpenedSave<'_>, edits: &[(String, String)]) -> Result<Vec<u8>, AppError>
    {
        return answer_bytes(&self.edit(opened, edits)?);
    }

    /// The codec's answer to edits of a save. Of two values for one field the last one counts.
    fn edit(&self, opened: &OpenedSave<'_>, edits: &[(String, String)]) -> Result<serde_json::Value, AppError>
    {
        let last: BTreeMap<&str, usize> = edits.iter().enumerate().map(|(at, (address, _))| return (address.as_str(), at)).collect();
        let is_last = |(at, (address, _)): &(usize, &(String, String))| return last.get(address.as_str()) == Some(at);
        let last_ones = edits.iter().enumerate().filter(is_last).map(|(_, edit)| return edit);
        let edits: Vec<(&str, Cow<'_, str>)> =
            last_ones.map(|(address, value)| return (address.as_str(), self.value_to_set(opened, address, value))).collect();
        return self.invoke(serde_json::json!({
            "action": "apply_edits",
            "bytes_hex": CodecSet::encode_plugin_hex(opened.bytes),
            "edits": edits,
        }));
    }

    /// A value as the codec reads it: a number may be written with a dollar sign and commas,
    /// as it is shown, and a text is left alone.
    fn value_to_set<'v>(&self, opened: &OpenedSave<'_>, address: &str, value: &'v str) -> Cow<'v, str>
    {
        let plain = plain_number(value);
        let is_text = || return self.resolve(opened.bytes, address).is_ok_and(|field| return field.kind == FieldKind::Text);
        return if plain == value || is_text() { Cow::Borrowed(value) } else { plain };
    }

    fn resolve(&self, bytes: &[u8], address: &str) -> Result<ResolvedField, AppError>
    {
        let response = self.invoke(serde_json::json!({
            "action": "resolve",
            "bytes_hex": CodecSet::encode_plugin_hex(bytes),
            "address": address,
        }))?;
        return serde_json::from_value(response)
            .map_err(|err| return AppError::Usage(format!("save plugin returned invalid field: {err}")));
    }

    pub(super) fn invoke(&self, payload: serde_json::Value) -> Result<serde_json::Value, AppError>
    {
        let response = CodecSet::invoke_plugin(
            &self.plugin,
            Path::new("."),
            PluginOperation::SaveCodec.id(),
            &payload,
        )?;
        if let Some(error) = response.get("error").and_then(serde_json::Value::as_str)
        {
            return Err(AppError::Usage(error.to_string()));
        }
        return Ok(response);
    }

    /// Where the fields at some addresses lie in a save: the address, the first
    /// byte and how many there are. What the codec does not list is left out.
    pub(super) fn places(&self, bytes: &[u8], addresses: &[&str]) -> Result<Vec<(String, usize, usize)>, AppError>
    {
        let response = self.invoke(serde_json::json!({
            "action": "list_fields",
            "bytes_hex": CodecSet::encode_plugin_hex(bytes),
        }))?;
        let table: String = answer_field(&response, "fields")?;
        let wanted: BTreeSet<&str> = addresses.iter().copied().collect();
        let fields = table.lines().filter(|line| return line.split('\t').next().is_some_and(|address| return wanted.contains(address)));
        return Ok(fields
            .filter_map(listed_field)
            .map(|field| {
                let length = field.length();
                return (field.address, field.offset, length);
            })
            .collect());
    }

    /// Read edited bytes back, refusing a save whose checksum does not verify.
    /// Returns the codec's notes about it.
    fn verify(&self, bytes: &[u8]) -> Result<Vec<String>, AppError>
    {
        let (is_sound, notes) = self.checksum(bytes)?;
        if !is_sound
        {
            return Err(AppError::Tool("the edited save checksum does not verify".to_string()));
        }
        return Ok(notes);
    }

    /// Whether the save's own checksum matches its bytes, and the codec's notes.
    fn checksum(&self, bytes: &[u8]) -> Result<(bool, Vec<String>), AppError>
    {
        let response = self.invoke(serde_json::json!({
            "action": "verify_bytes",
            "bytes_hex": CodecSet::encode_plugin_hex(bytes),
        }))?;
        return Ok((answer_field(&response, "checksum_ok")?, answer_field(&response, "notes")?));
    }
}

/// Read one required field of a codec's answer.
pub(super) fn answer_field<T: serde::de::DeserializeOwned>(
    response: &serde_json::Value,
    key: &str,
) -> Result<T, AppError>
{
    let Some(value) = response.get(key) else
    {
        return Err(AppError::Usage(format!("save plugin response is missing `{key}`")));
    };
    return serde_json::from_value(value.clone()).map_err(|err| {
        return AppError::Usage(format!("save plugin returned an invalid `{key}`: {err}"));
    });
}

#[derive(Debug)]
pub struct PluginSave
{
    pub codec: SaveCodec,
    pub bytes: Vec<u8>,
    pub blocks: Vec<SaveBlock>,
    pub notes: Vec<String>,
    checksum_ok: bool,
    /// The fields the codec listed, so that showing one does not ask again.
    fields: OnceLock<BTreeMap<String, ResolvedField>>,
}

impl PluginSave
{
    /// These bytes as the state an edit of `path` starts from.
    pub fn opened<'a>(&'a self, path: &'a Path) -> OpenedSave<'a>
    {
        return OpenedSave::file(path, &self.bytes);
    }

    pub fn parse(codec: SaveCodec, bytes: Vec<u8>) -> Result<Self, AppError>
    {
        let response = codec.invoke(serde_json::json!({
            "action": "parse_save",
            "bytes_hex": CodecSet::encode_plugin_hex(&bytes),
        }))?;
        let blocks: Vec<SaveBlock> = answer_field(&response, "blocks")?;
        let outside = blocks.iter().find(|block| {
            return block
                .payload_offset
                .checked_add(block.length)
                .is_none_or(|end| return end > bytes.len());
        });
        if let Some(block) = outside
        {
            return Err(AppError::Usage(format!(
                "save plugin returned block {} outside the {} byte save",
                block.number,
                bytes.len()
            )));
        }
        return Ok(Self {
            blocks,
            notes: answer_field(&response, "notes")?,
            checksum_ok: answer_field(&response, "checksum_ok")?,
            codec,
            bytes,
            fields: OnceLock::new(),
        });
    }

    pub fn payload(&self, number: usize) -> &[u8]
    {
        let Some(block) = self.blocks.get(number) else
        {
            return &[];
        };
        let end = block.payload_offset.saturating_add(block.length);
        return self.bytes.get(block.payload_offset..end).unwrap_or(&[]);
    }

    pub fn checksum_ok(&self) -> bool
    {
        return self.checksum_ok;
    }
}

/// Every named field of the save with its current value.
pub fn enumerate(save: &PluginSave) -> Result<Vec<FieldEntry>, AppError>
{
    let response = save.codec.invoke(serde_json::json!({
        "action": "list_fields",
        "bytes_hex": CodecSet::encode_plugin_hex(&save.bytes),
    }))?;
    let table: String = answer_field(&response, "fields")?;
    let mut entries = Vec::new();
    let mut fields = BTreeMap::new();
    for line in table.lines()
    {
        let field = listed_field(line)
            .ok_or_else(|| return AppError::Tool(format!("the save plugin lists a field that cannot be read: `{line}`")))?;
        if let Some(value) = field.read(&save.bytes)
        {
            entries.push(FieldEntry { address: field.address.clone(), value });
            fields.insert(field.address.clone(), field);
        }
    }
    // A second listing of the same save finds the same fields.
    let _ = save.fields.set(fields);
    return Ok(entries);
}

/// One line of the codec's listing: address, block, offset, kind and text
/// length, with tabs between them.
fn listed_field(line: &str) -> Option<ResolvedField>
{
    let mut parts = line.split('\t');
    let field = ResolvedField {
        address: parts.next()?.to_string(),
        block: parts.next()?.parse().ok()?,
        offset: parts.next()?.parse().ok()?,
        kind: FieldKind::named(parts.next()?)?,
        text_len: parts.next()?.parse().ok()?,
    };
    return parts.next().is_none().then_some(field);
}

pub fn resolve(save: &PluginSave, address: &str) -> Result<ResolvedField, AppError>
{
    if let Some(field) = save.fields.get().and_then(|fields| return fields.get(address).cloned())
    {
        return Ok(field);
    }
    return save.codec.resolve(&save.bytes, address);
}

pub fn preset_edits(save: &PluginSave, name: &str) -> Result<Vec<(String, String)>, AppError>
{
    let response = save.codec.invoke(serde_json::json!({
        "action": "preset_edits",
        "bytes_hex": CodecSet::encode_plugin_hex(&save.bytes),
        "name": name,
    }))?;
    return answer_field(&response, "edits");
}

/// What the codec's preset `text` wants, asked of one state of a save: `working` has
/// the edits made so far, and `saved` is the file. List the fields of `saved` first:
/// the codec is asked for each one that is not known yet.
pub fn fit_codec_preset(working: &PluginSave, saved: &PluginSave, text: PresetText) -> Result<FittedPreset, AppError>
{
    let mut wanted = Vec::new();
    for (address, value) in preset_edits(working, &text.id)?
    {
        let held = resolve(saved, &address).ok().and_then(|field| return field.read(&saved.bytes));
        wanted.push(WantedValue { is_held: held.as_ref() == Some(&value), address, value, is_least: false, is_unproven: false });
    }
    return Ok(FittedPreset::new(text, wanted));
}

/// Read a save with the codec of `game`, or of the game the file belongs to.
pub fn read_save(path: &Path, game: Option<&Path>) -> Result<PluginSave, AppError>
{
    let codec = SaveCodec::for_save(path, game)?;
    return read_save_with(codec, path);
}

/// Read a save with a codec already chosen.
pub fn read_save_with(codec: SaveCodec, path: &Path) -> Result<PluginSave, AppError>
{
    return PluginSave::parse(codec, fs::read(path)?);
}

/// Describe a save's blocks and decoded sections, with the codec of `game` or
/// of the game the file belongs to.
pub fn dump_save(path: &Path, game: Option<&Path>) -> Result<SaveDump, AppError>
{
    let bytes = fs::read(path)?;
    let response = SaveCodec::for_save(path, game)?.invoke(serde_json::json!({
        "action": "dump_save",
        "bytes_hex": CodecSet::encode_plugin_hex(&bytes),
    }))?;
    return serde_json::from_value(response)
        .map_err(|err| return AppError::Usage(format!("save plugin returned invalid dump: {err}")));
}

/// The edited save bytes of a codec's answer.
pub(super) fn answer_bytes(response: &serde_json::Value) -> Result<Vec<u8>, AppError>
{
    let text: String = answer_field(response, "bytes_hex")?;
    return CodecSet::decode_plugin_hex(&text).map_err(AppError::Usage);
}

/// Apply edits to a save with the codec that reads it, either to a new file or in
/// place after a verified backup.
pub fn edit_save(
    codec: &SaveCodec,
    opened: OpenedSave<'_>,
    edits: &[(String, String)],
    options: &LayoutPatchOptions,
) -> Result<EditReport, AppError>
{
    let route = load_route(opened.path, opened.bytes, codec.game.as_deref())?;
    let request = ChangeRequest { opened, route: route.as_ref(), codec: Some(codec), edits, marks: &[] };
    let report = ChangePlan::of(&request)?.write(&request, options)?;
    return Ok(EditReport::from(report));
}

impl From<LayoutEditReport> for EditReport
{
    fn from(report: LayoutEditReport) -> Self
    {
        let changes = report.changes.into_iter();
        return Self {
            source: report.source,
            source_sha256: report.source_sha256,
            output: report.output,
            output_sha256: report.output_sha256,
            backup: report.backup,
            backup_sha256: report.backup_sha256,
            checksum_ok: report.checksum_ok,
            changes: changes.map(|change| return EditChange { address: change.address, old: change.old, new: change.new }).collect(),
            findings: report.findings,
            notes: report.notes,
            in_set: report.in_set,
        };
    }
}

/// The save with edits made by its codec, not written yet.
pub(super) fn apply_codec_edits(
    codec: &SaveCodec,
    opened: &OpenedSave<'_>,
    edits: &[(String, String)],
) -> Result<AppliedLayout, AppError>
{
    let source = opened.path;
    codec.require_whole(opened)?;
    let response = codec.edit(opened, edits)?;
    let changes: Vec<EditChange> = answer_field(&response, "changes")?;
    let SettledEdit { bytes, moved, mut notes } = codec.settle(source, opened.bytes, answer_bytes(&response)?)?;
    let mut changes: Vec<LayoutEditChange> = changes
        .into_iter()
        .map(|change| return LayoutEditChange { address: change.address, old: change.old, new: change.new })
        .collect();
    notes.extend(codec.verify(&bytes)?);
    let route = load_route(source, opened.bytes, codec.game.as_deref()).ok().flatten();
    let sheet = route.and_then(|route| return sheet_of_package(&route.package.id).ok().flatten()).unwrap_or_default();
    let changed = changes.iter().filter(|change| return change.is_another_value());
    let reason = edit_reason(&sheet, changed.map(|change| return change.address.as_str()));
    changes.extend(moved);
    return Ok(AppliedLayout { bytes, changes, renames: Vec::new(), notes, followed: Vec::new(), reason });
}

/// What is copied from one save into a copy of another.
#[derive(Clone, Copy, Debug)]
pub struct CopyRequest<'a>
{
    pub source: &'a Path,
    pub target: &'a Path,
    /// The new file for the copy of `target`.
    pub output: &'a Path,
    pub blocks: &'a [usize],
    pub prefixes: &'a [String],
}

/// A copy worked out in memory, with everything there is to say about it.
pub struct CopyPlan
{
    pub copied: Vec<String>,
    pub notes: Vec<String>,
    pub findings: Vec<ChangeFinding>,
    source_sha256: String,
    target_bytes: Vec<u8>,
    edited: Vec<u8>,
}

impl CopyPlan
{
    /// Write the copy, unless something stops it or a risky part of it is not
    /// agreed to.
    pub fn write(self, request: &CopyRequest<'_>, consent: &Consent) -> Result<CopyReport, AppError>
    {
        require_agreement(&self.findings, consent)?;
        let target = OpenedSave::file(request.target, &self.target_bytes);
        let written = target.write_derived(request.output, &self.edited, &format!("copied from {}", request.source.display()))?;
        return Ok(CopyReport {
            source: request.source.display().to_string(),
            source_sha256: self.source_sha256,
            target: request.target.display().to_string(),
            target_sha256: target.sha256(),
            output: request.output.display().to_string(),
            output_sha256: written.sha256(),
            checksum_ok: true,
            copied: self.copied,
            findings: self.findings,
            notes: self.notes,
        });
    }
}

/// Copy whole blocks or named fields from one save into a derived copy of
/// another, with the codec that reads both. Nothing is written yet.
pub fn plan_copy(codec: &SaveCodec, request: &CopyRequest<'_>) -> Result<CopyPlan, AppError>
{
    let CopyRequest { source: source_path, target: target_path, output: output_path, blocks, prefixes: address_prefixes } = *request;
    if blocks.is_empty() && address_prefixes.is_empty()
    {
        return Err(AppError::Usage(
            "saves copy needs at least one --block or --address selector".to_string(),
        ));
    }
    refuse_existing(output_path)?;
    refuse_save_in_play(output_path)?;
    if output_path == source_path || output_path == target_path
    {
        return Err(AppError::Usage(
            "saves copy writes a new file; --output must differ from the source and target"
                .to_string(),
        ));
    }
    let source_bytes = fs::read(source_path)?;
    let target_bytes = fs::read(target_path)?;
    for (path, bytes) in [(source_path, &source_bytes), (target_path, &target_bytes)]
    {
        if !codec.checksum(bytes)?.0
        {
            return Err(damaged_save_error(path));
        }
    }
    let response = codec.invoke(serde_json::json!({
        "action": "copy_state",
        "source_hex": CodecSet::encode_plugin_hex(&source_bytes),
        "target_hex": CodecSet::encode_plugin_hex(&target_bytes),
        "blocks": blocks,
        "prefixes": address_prefixes,
    }))?;
    let copied: Vec<String> = answer_field(&response, "copied")?;
    let mut notes: Vec<String> = answer_field(&response, "notes")?;
    let SettledEdit { bytes: edited, moved, notes: untold } = codec.settle(target_path, &target_bytes, answer_bytes(&response)?)?;
    notes.extend(untold);
    notes.extend(moved.iter().map(|field| {
        return format!("{} went with it, from {} to {}", field.address, field.old, field.new);
    }));
    notes.extend(codec.verify(&edited)?);
    let route = load_route(target_path, &target_bytes, codec.game.as_deref())?;
    let findings = check_edited_save(route.as_ref(), &target_bytes, &edited)?;
    return Ok(CopyPlan { copied, notes, findings, source_sha256: super::content_identity::sha256_bytes(&source_bytes), target_bytes, edited });
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn to_file(output: &Path) -> LayoutPatchOptions
    {
        return LayoutPatchOptions { output: Some(output.to_path_buf()), ..LayoutPatchOptions::default() };
    }

    #[test]
    fn a_preset_of_a_codec_tells_what_is_left_and_writes_nothing_when_that_is_nothing()
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-codec-preset-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create fixture root");
        let (source, richer) = (root.join("GTASAsf1.b"), root.join("GTASAsf2.b"));
        fs::write(&source, sample_save_for_editing()).expect("write source save");
        let left = |save: &PluginSave, name: &str| {
            let text = PresetText { id: name.to_string(), name: name.to_string(), description: String::new() };
            return fit_codec_preset(save, save, text).expect("the preset fits").changes(|_| return None).len();
        };
        let options = |output: Option<&Path>| {
            let output = output.map(Path::to_path_buf);
            return LayoutPatchOptions { output, backup_dir: Some(root.join("backups")), ..LayoutPatchOptions::default() };
        };
        let save = read_save(&source, None).expect("read the save");
        assert!(left(&save, "money-rich") > 0 && left(&save, "horseshoes-complete") > 0);
        let rich = preset_edits(&save, "money-rich").expect("the preset has edits");
        edit_save(&save.codec, save.opened(&source), &rich, &options(Some(&richer))).expect("write what the preset wants");

        let done = read_save(&richer, None).expect("read the richer save");
        assert_eq!(left(&done, "money-rich"), 0);
        let rich = preset_edits(&done, "money-rich").expect("the preset still names its field");
        let refused = edit_save(&done.codec, done.opened(&richer), &rich, &options(None)).expect_err("the save has it already");
        assert!(refused.to_string().contains("holds all of it already"), "{refused}");
        assert_eq!(fs::read(&richer).expect("read the file again"), done.bytes);
        assert!(!root.join("backups").exists(), "no backup of a save that nobody changed");
        fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn an_edit_keeps_to_the_limits_of_the_package_and_moves_the_totals_of_the_save()
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-codec-edit-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create fixture root");
        let source = root.join("GTASAsf1.b");
        fs::write(&source, sample_save_for_editing()).expect("write source save");
        let save = read_save(&source, None).expect("parse save through plugin");
        let output = root.join("edited.b");
        let edit = |edits: &[(&str, &str)]| {
            let edits: Vec<(String, String)> = edits.iter().map(|(at, value)| return ((*at).to_string(), (*value).to_string())).collect();
            return edit_save(&save.codec, save.opened(&source), &edits, &to_file(&output));
        };
        let beyond = [
            ("player.0.wanted_level", "200", "takes at most 6, and 200 is more"),
            ("player.0.health", "-5", "takes at least"),
            ("header.hour", "99", "takes at most 23, and 99 is more"),
        ];
        for (address, value, why) in beyond
        {
            let refused = edit(&[(address, value)]).expect_err("a value beyond the limit").to_string();
            assert!(refused.contains(why), "{address}: {refused}");
            assert!(!output.exists(), "{address} was refused, so nothing is written");
        }
        let report = edit(&[("stunt_jump.1.completed", "true"), ("player.0.wanted_level", "2")]).expect("an edit within the limits");
        let total = report.changes.iter().find(|change| return change.address == "stats.int[25]").expect("the total of the jumps");
        // One was done already, though this small save counts none.
        assert_eq!((total.old.as_str(), total.new.as_str()), ("0", "2"));
        assert!(report.checksum_ok && read_save(&output, None).expect("read the edited save").checksum_ok());
        fs::remove_file(&output).expect("make room for the next edit");
        // An amount may be written as it is shown, and a name of figures stays a name.
        let report = edit(&[("player_info.money", "$1,250,000"), ("header.name", "1,000")]).expect("both can be read");
        let new = |address: &str| return report.changes.iter().find(|change| return change.address == address).map(|change| return change.new.as_str());
        assert_eq!([new("player_info.money"), new("header.name")], [Some("1250000"), Some("1,000")]);
        let refused = edit(&[("player_info.money", "12,5")]).expect_err("that could be another number").to_string();
        assert!(refused.contains("12,5"), "{refused}");
        fs::remove_file(&output).expect("make room for the next edit");
        // The save has room for more health than the longest bar shows.
        for (health, is_told) in [("176", false), ("250", true)]
        {
            let report = edit(&[("player.0.health", health)]).expect("the save can hold it");
            let told = report.findings.iter().find(|finding| return finding.why.iter().any(|why| return why.contains("from 1 to 176")));
            assert_eq!(told.map(|finding| return finding.what.as_str()), is_told.then_some("Health"), "{health}: {:?}", report.findings);
            fs::remove_file(&output).expect("make room for the next edit");
        }
        fs::write(&source, sample_save_with_districts()).expect("write a save with districts");
        let save = read_save(&source, None).expect("parse the save with districts");
        let edits = [("zone.pop.166.gang.1".to_string(), "90".to_string())];
        let taken = edit_save(&save.codec, save.opened(&source), &edits, &to_file(&output)).expect("take a district");
        let with_it: Vec<&str> = taken.changes.iter().map(|change| return change.address.as_str()).collect();
        assert!(["stats.int[116]", "zone.pop[166].color_g"].iter().all(|field| return with_it.contains(field)), "{with_it:?}");
        fs::remove_dir_all(&root).expect("remove the fixture");
    }

    #[test]
    fn save_editor_plugin_edits_copies_and_derives_a_save()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-plugin-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create fixture root");
        let source = root.join("GTASAsf1.b");
        fs::write(&source, sample_save_for_editing()).expect("write source save");
        let save = read_save(&source, None).expect("parse save through plugin");
        let whole = enumerate(&save).expect("list the fields");
        assert!(whole.len() > 1000);
        for entry in whole.iter().step_by(97)
        {
            let field = resolve(&save, &entry.address).expect("a listed field is found again");
            assert_eq!(field.read(&save.bytes).as_ref(), Some(&entry.value), "{}", entry.address);
        }
        for line in ["", "tags.0\t20\t9\tU8", "tags.0\t20\t9\tU64\t0", "tags.0\t20\t9\tU8\t0\t1"]
        {
            assert!(listed_field(line).is_none(), "`{line}`");
        }
        assert!(listed_field("tags.0\t20\t9\tU8\t0").is_some());
        assert!(!save.codec.presets().expect("list the presets").is_empty());
        let presets = preset_edits(&save, "money-rich").expect("preset edits");
        let edited = root.join("edited.b");
        let report =
            edit_save(&save.codec, save.opened(&source), &presets, &to_file(&edited)).expect("edit save");
        assert!(report.checksum_ok);
        assert!(read_save(&edited, None).expect("reparse edited").checksum_ok());
        let copy = root.join("copy.b");
        let request = CopyRequest { source: &source, target: &edited, output: &copy, blocks: &[15], prefixes: &[] };
        plan_copy(&save.codec, &request).and_then(|plan| return plan.write(&request, &Consent::default())).expect("copy state");
        assert!(read_save(&copy, None).expect("reparse copied").checksum_ok());
        let mut document = open_save_document(&source, None).expect("open document");
        let name = document.typed_value("name", "2");
        assert_eq!(name, serde_json::json!("2"), "a text field keeps a typed number as text");
        // The codec leaves out what is no number, and that is told.
        let refused = document.set("money", serde_json::json!("1,000")).expect_err("this is no sum of money").to_string();
        assert!(refused.contains("`1,000` is no value for `money`"), "{refused}");
        document.set("name", serde_json::json!("Edited Name")).expect("set the name");
        let money = document.typed_value("money", "4242");
        document.set("money", money).expect("set the money");
        let refused = document.set("stars", serde_json::json!(5)).expect_err("a field the codec does not offer");
        assert!(refused.to_string().contains("money, name"), "{refused}");
        let derived = root.join("derived.b");
        let derived_report = document.write_derived(&derived, &Consent::default()).expect("write derived");
        assert!(!derived_report.changes.is_empty());
        let reopened = open_save_document(&derived, None).expect("reopen derived");
        assert_eq!(reopened.field("name"), Some(&serde_json::json!("Edited Name")));
        assert_eq!(reopened.field("money"), Some(&serde_json::json!(4242)));
        fs::remove_dir_all(&root).expect("remove fixture root");
    }
}
