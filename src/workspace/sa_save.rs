//! Package-plugin facade for GTA SA save parsing, field inspection, presets and
//! derived editing.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::capabilities::{
    PluginOperation, PluginScope, require_operation_plugin, sole_operation_plugin,
};
use crate::prelude::*;
use std::cell::RefCell;

#[cfg(test)]
pub(crate) use sa_mod_manager_gta_sa_save::sample_save_for_editing;

#[cfg(test)]
mod layout_parity;

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct SaveBlock
{
    pub(crate) number: usize,
    pub(crate) name: String,
    pub(crate) payload_offset: usize,
    pub(crate) length: usize,
    #[serde(default)]
    pub(crate) gap_after: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub(crate) enum FieldKind
{
    U8,
    U16,
    U32,
    I32,
    F32,
    Bool,
    Text,
}

impl FieldKind
{
    fn width(self, text_len: usize) -> usize
    {
        return match self
        {
            Self::U8 | Self::Bool => 1,
            Self::U16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::Text => text_len,
        };
    }
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct ResolvedField
{
    pub(crate) address: String,
    pub(crate) block: usize,
    pub(crate) offset: usize,
    pub(crate) kind: FieldKind,
    pub(crate) text_len: usize,
}

impl ResolvedField
{
    pub(crate) fn read(&self, bytes: &[u8]) -> Option<String>
    {
        let u32_at = |offset: usize| -> Option<u32> {
            return Some(u32::from_le_bytes(
                bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
            ));
        };
        return match self.kind
        {
            FieldKind::U8 => bytes.get(self.offset).map(|value| value.to_string()),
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
pub(crate) struct FieldEntry
{
    pub(crate) address: String,
    pub(crate) value: String,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct PresetInfo
{
    pub(crate) name: String,
    pub(crate) description: String,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct CopyReport
{
    pub(crate) source: String,
    pub(crate) source_sha256: String,
    pub(crate) target: String,
    pub(crate) target_sha256: String,
    pub(crate) output: String,
    pub(crate) output_sha256: String,
    pub(crate) checksum_ok: bool,
    pub(crate) copied: Vec<String>,
    pub(crate) notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct EditChange
{
    pub(crate) address: String,
    pub(crate) old: String,
    pub(crate) new: String,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct EditReport
{
    pub(crate) source: String,
    pub(crate) source_sha256: String,
    pub(crate) output: String,
    pub(crate) output_sha256: String,
    pub(crate) backup: Option<String>,
    pub(crate) backup_sha256: Option<String>,
    pub(crate) checksum_ok: bool,
    pub(crate) changes: Vec<EditChange>,
    pub(crate) notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct HeaderView
{
    pub(crate) version: u32,
    pub(crate) version_bytes: String,
    pub(crate) save_name: String,
    pub(crate) weather: u16,
    pub(crate) hour: u8,
    pub(crate) minute: u8,
    pub(crate) month: u8,
    pub(crate) day: u8,
    pub(crate) game_speed: f32,
    pub(crate) has_ever_cheated: bool,
    pub(crate) riot_mode: bool,
    pub(crate) max_wanted_level: u32,
    pub(crate) money_drop_enabled: bool,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct ScriptView
{
    pub(crate) global_bytes: usize,
    pub(crate) global_count: usize,
    pub(crate) scm_size: u32,
    pub(crate) mission_count: u32,
    pub(crate) thread_count: u32,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct PlayerView
{
    pub(crate) handle: u32,
    pub(crate) model: u32,
    pub(crate) health: f32,
    pub(crate) armor: f32,
    pub(crate) wanted_level: u8,
    pub(crate) chaos: u32,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct PlayerInfoView
{
    pub(crate) money: i64,
    pub(crate) money_on_screen: u32,
    pub(crate) wasted_or_busted: bool,
    pub(crate) infinite_run: bool,
    pub(crate) fast_reload: bool,
    pub(crate) fireproof: bool,
    pub(crate) max_health: u8,
    pub(crate) max_armor: u8,
    pub(crate) free_busted: bool,
    pub(crate) free_wasted: bool,
    pub(crate) driveby: bool,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct StatsView
{
    pub(crate) float_stats: Vec<f32>,
    pub(crate) int_stats: Vec<u32>,
    pub(crate) peds_killed: Vec<u32>,
    pub(crate) last_mission: String,
    pub(crate) radio_play_counts: Vec<u32>,
    pub(crate) mission_attempts: Vec<u32>,
    pub(crate) stat_messages: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct TagsView
{
    pub(crate) count: usize,
    pub(crate) alphas: Vec<u8>,
    pub(crate) fully_painted: usize,
    pub(crate) unpainted: usize,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct GangWarsView
{
    pub(crate) enabled: bool,
    pub(crate) stage: u32,
    pub(crate) attack_gang: u32,
    pub(crate) second_gang: u32,
    pub(crate) strength: u32,
    pub(crate) previous_territories: f32,
    pub(crate) current_territories: f32,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub(crate) struct StuntJumpsView
{
    pub(crate) count: usize,
    pub(crate) completed: Vec<usize>,
    pub(crate) found: Vec<usize>,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct SaSaveDump
{
    pub(crate) size: usize,
    pub(crate) checksum_ok: bool,
    pub(crate) stored_checksum: u32,
    pub(crate) additive_checksum: u32,
    pub(crate) padding_start: usize,
    pub(crate) blocks: Vec<SaveBlock>,
    pub(crate) header: Option<HeaderView>,
    pub(crate) script: Option<ScriptView>,
    pub(crate) players: Vec<PlayerView>,
    pub(crate) player_info: Option<PlayerInfoView>,
    pub(crate) stats: Option<StatsView>,
    pub(crate) tags: Option<TagsView>,
    pub(crate) gang_wars: Option<GangWarsView>,
    pub(crate) stunt_jumps: Option<StuntJumpsView>,
    pub(crate) notes: Vec<String>,
}

impl Default for SaSaveDump
{
    fn default() -> Self
    {
        return Self {
            size: 0,
            checksum_ok: false,
            stored_checksum: 0,
            additive_checksum: 0,
            padding_start: 0,
            blocks: Vec::new(),
            header: None,
            script: None,
            players: Vec::new(),
            player_info: None,
            stats: None,
            tags: None,
            gang_wars: None,
            stunt_jumps: None,
            notes: Vec::new(),
        };
    }
}

/// What the packages are asked for when no save codec answers.
const CODEC_FEATURE: &str = "the save codec plugin";

/// The save codec of the game a save belongs to. Every later question about a
/// save goes to the codec that read it.
#[derive(Clone, Debug)]
pub(crate) struct SaveCodec
{
    plugin: ExternalPluginSpec,
}

impl SaveCodec
{
    /// The codec for `save`: the one of the game installed at `game`, or of
    /// the game the file belongs to when none is named.
    pub(crate) fn for_save(save: &Path, game: Option<&Path>) -> Result<Self, AppError>
    {
        let scope = PluginScope::for_save(save, game);
        return Ok(Self {
            plugin: require_operation_plugin(scope, PluginOperation::SaveCodec, CODEC_FEATURE)?,
        });
    }

    /// The one codec that reads both saves. Two saves read by different codecs
    /// have no fields in common to compare or copy.
    pub(crate) fn for_both_saves(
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

    /// The codec to ask about itself, with no save at hand: the one of the game
    /// installed at `game`, or the only one loaded.
    pub(crate) fn for_game(game: Option<&Path>) -> Result<Self, AppError>
    {
        let operation = PluginOperation::SaveCodec;
        let plugin = match game
        {
            Some(root) =>
            {
                require_operation_plugin(PluginScope::GameRoot(root), operation, CODEC_FEATURE)?
            }
            None => sole_operation_plugin(operation, CODEC_FEATURE)?,
        };
        return Ok(Self { plugin });
    }

    /// The edits this codec offers by name.
    pub(crate) fn presets(&self) -> Result<Vec<PresetInfo>, AppError>
    {
        let response = self.invoke(serde_json::json!({ "action": "preset_list" }))?;
        return answer_field(&response, "presets");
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

    /// Read edited bytes back, refusing a save whose checksum does not verify.
    /// Returns the codec's notes about it.
    fn verify(&self, bytes: &[u8]) -> Result<Vec<String>, AppError>
    {
        let response = self.invoke(serde_json::json!({
            "action": "verify_bytes",
            "bytes_hex": CodecSet::encode_plugin_hex(bytes),
        }))?;
        if !answer_field::<bool>(&response, "checksum_ok")?
        {
            return Err(AppError::Tool("the edited save checksum does not verify".to_string()));
        }
        return answer_field(&response, "notes");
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
pub(crate) struct SaSaveFile
{
    pub(crate) codec: SaveCodec,
    pub(crate) bytes: Vec<u8>,
    pub(crate) blocks: Vec<SaveBlock>,
    pub(crate) padding_start: usize,
    pub(crate) notes: Vec<String>,
    checksum_ok: bool,
    stored_checksum: u32,
}

impl SaSaveFile
{
    pub(crate) fn parse(codec: SaveCodec, bytes: Vec<u8>) -> Result<Self, AppError>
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
            padding_start: answer_field(&response, "padding_start")?,
            notes: answer_field(&response, "notes")?,
            checksum_ok: answer_field(&response, "checksum_ok")?,
            stored_checksum: answer_field(&response, "stored_checksum")?,
            codec,
            bytes,
        });
    }

    pub(crate) fn payload(&self, number: usize) -> &[u8]
    {
        let Some(block) = self.blocks.get(number) else
        {
            return &[];
        };
        let end = block.payload_offset.saturating_add(block.length);
        return self.bytes.get(block.payload_offset..end).unwrap_or(&[]);
    }

    pub(crate) fn checksum_ok(&self) -> bool
    {
        return self.checksum_ok;
    }

    pub(crate) fn stored_checksum(&self) -> u32
    {
        return self.stored_checksum;
    }
}

thread_local! {
    static FIELD_CACHE: RefCell<BTreeMap<(usize, usize), BTreeMap<String, ResolvedField>>> =
        const { RefCell::new(BTreeMap::new()) };
}

fn cache_key(save: &SaSaveFile) -> (usize, usize)
{
    return (save.bytes.as_ptr() as usize, save.bytes.len());
}

/// One named field in the codec's listing of a save.
#[derive(serde::Deserialize)]
struct ListedField
{
    address: String,
    value: String,
    field: ResolvedField,
}

/// Every named field of the save with its current value.
pub(crate) fn enumerate(save: &SaSaveFile) -> Result<Vec<FieldEntry>, AppError>
{
    let response = save.codec.invoke(serde_json::json!({
        "action": "enumerate_resolved",
        "bytes_hex": CodecSet::encode_plugin_hex(&save.bytes),
    }))?;
    let listed: Vec<ListedField> = answer_field(&response, "entries")?;
    let mut entries = Vec::new();
    let mut fields = BTreeMap::new();
    for ListedField { address, value, field } in listed
    {
        fields.insert(address.clone(), field);
        entries.push(FieldEntry { address, value });
    }
    FIELD_CACHE.with(|cache| {
        cache.borrow_mut().insert(cache_key(save), fields);
    });
    return Ok(entries);
}

pub(crate) fn resolve(save: &SaSaveFile, address: &str) -> Result<ResolvedField, AppError>
{
    let cached = FIELD_CACHE.with(|cache| {
        return cache
            .borrow()
            .get(&cache_key(save))
            .and_then(|fields| fields.get(address).cloned());
    });
    if let Some(field) = cached
    {
        return Ok(field);
    }
    let response = save.codec.invoke(serde_json::json!({
        "action": "resolve",
        "bytes_hex": CodecSet::encode_plugin_hex(&save.bytes),
        "address": address,
    }))?;
    return serde_json::from_value(response)
        .map_err(|err| return AppError::Usage(format!("save plugin returned invalid field: {err}")));
}

pub(crate) fn preset_edits(save: &SaSaveFile, name: &str) -> Result<Vec<(String, String)>, AppError>
{
    let response = save.codec.invoke(serde_json::json!({
        "action": "preset_edits",
        "bytes_hex": CodecSet::encode_plugin_hex(&save.bytes),
        "name": name,
    }))?;
    return answer_field(&response, "edits");
}

/// Read a save with the codec of `game`, or of the game the file belongs to.
pub(crate) fn read_save(path: &Path, game: Option<&Path>) -> Result<SaSaveFile, AppError>
{
    let codec = SaveCodec::for_save(path, game)?;
    return read_save_with(codec, path);
}

/// Read a save with a codec already chosen.
pub(crate) fn read_save_with(codec: SaveCodec, path: &Path) -> Result<SaSaveFile, AppError>
{
    return SaSaveFile::parse(codec, fs::read(path)?);
}

/// Describe a save's blocks and decoded sections, with the codec of `game` or
/// of the game the file belongs to.
pub(crate) fn dump_save(path: &Path, game: Option<&Path>) -> Result<SaSaveDump, AppError>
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

fn unix_now() -> u64
{
    return std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

fn default_backup_directory() -> PathBuf
{
    let base = crate::settings::manager_config_directory()
        .unwrap_or_else(std::env::temp_dir);
    return base.join("save-editor-backups");
}

fn backup_path(source: &Path, directory: &Path) -> PathBuf
{
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("save");
    let stamp = unix_now();
    let mut candidate = directory.join(format!("{stem}-{stamp}.b"));
    let mut counter = 1u32;
    while candidate.exists()
    {
        candidate = directory.join(format!("{stem}-{stamp}-{counter}.b"));
        counter = counter.saturating_add(1);
    }
    return candidate;
}

/// Apply edits to a save with the codec that reads it, either to `output` or in
/// place after a verified backup.
pub(crate) fn edit_save(
    codec: &SaveCodec,
    source: &Path,
    output: Option<&Path>,
    backup_dir: Option<&Path>,
    edits: &[(String, String)],
) -> Result<EditReport, AppError>
{
    if edits.is_empty()
    {
        return Err(AppError::Usage("no edits were given".to_string()));
    }
    let original = fs::read(source)?;
    let source_sha256 = sha256_file(source)?;
    let response = codec.invoke(serde_json::json!({
        "action": "apply_edits",
        "bytes_hex": CodecSet::encode_plugin_hex(&original),
        "edits": edits,
    }))?;
    let edited = answer_bytes(&response)?;
    let changes: Vec<EditChange> = answer_field(&response, "changes")?;
    let notes = codec.verify(&edited)?;
    let (destination, backup, backup_sha256) = match output
    {
        Some(output) =>
        {
            let source_now = sha256_file(source)?;
            if source_now != source_sha256
            {
                return Err(AppError::Tool(format!(
                    "source save {} changed while the derived save was prepared",
                    source.display()
                )));
            }
            sa_mod_manager_file_system::write_bytes_atomic(output, &edited)
                .map_err(|err| return AppError::Io(err))?;
            (output.to_path_buf(), None, None)
        }
        None =>
        {
            let directory = backup_dir
                .map(Path::to_path_buf)
                .unwrap_or_else(default_backup_directory);
            fs::create_dir_all(&directory)?;
            let backup = backup_path(source, &directory);
            sa_mod_manager_file_system::write_bytes_atomic(&backup, &original)
                .map_err(|err| return AppError::Io(err))?;
            let backup_sha = sha256_file(&backup)?;
            if backup_sha != source_sha256
            {
                return Err(AppError::Tool(format!(
                    "the backup {} does not match the original save hash",
                    backup.display()
                )));
            }
            sa_mod_manager_file_system::write_bytes_atomic(source, &edited)
                .map_err(|err| return AppError::Io(err))?;
            (source.to_path_buf(), Some(backup), Some(backup_sha))
        }
    };
    return Ok(EditReport {
        source: source.display().to_string(),
        source_sha256,
        output: destination.display().to_string(),
        output_sha256: sha256_file(&destination)?,
        backup: backup.map(|path| path.display().to_string()),
        backup_sha256,
        checksum_ok: true,
        changes,
        notes,
    });
}

/// Copy whole blocks or named fields from one save into a derived copy of
/// another, with the codec that reads both.
pub(crate) fn copy_state(
    codec: &SaveCodec,
    source_path: &Path,
    target_path: &Path,
    output_path: &Path,
    blocks: &[usize],
    address_prefixes: &[String],
) -> Result<CopyReport, AppError>
{
    if blocks.is_empty() && address_prefixes.is_empty()
    {
        return Err(AppError::Usage(
            "saves copy needs at least one --block or --address selector".to_string(),
        ));
    }
    if output_path == source_path || output_path == target_path
    {
        return Err(AppError::Usage(
            "saves copy writes a new file; --output must differ from the source and target"
                .to_string(),
        ));
    }
    let source_bytes = fs::read(source_path)?;
    let target_bytes = fs::read(target_path)?;
    let response = codec.invoke(serde_json::json!({
        "action": "copy_state",
        "source_hex": CodecSet::encode_plugin_hex(&source_bytes),
        "target_hex": CodecSet::encode_plugin_hex(&target_bytes),
        "blocks": blocks,
        "prefixes": address_prefixes,
    }))?;
    let edited = answer_bytes(&response)?;
    let copied: Vec<String> = answer_field(&response, "copied")?;
    let mut notes: Vec<String> = answer_field(&response, "notes")?;
    notes.extend(codec.verify(&edited)?);
    sa_mod_manager_file_system::write_bytes_atomic(output_path, &edited)
        .map_err(|err| return AppError::Io(err))?;
    return Ok(CopyReport {
        source: source_path.display().to_string(),
        source_sha256: sha256_file(source_path)?,
        target: target_path.display().to_string(),
        target_sha256: sha256_file(target_path)?,
        output: output_path.display().to_string(),
        output_sha256: sha256_file(output_path)?,
        checksum_ok: true,
        copied,
        notes,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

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
        assert!(enumerate(&save).expect("list the fields").len() > 1000);
        assert!(!save.codec.presets().expect("list the presets").is_empty());
        let presets = preset_edits(&save, "money-rich").expect("preset edits");
        let edited = root.join("edited.b");
        let report =
            edit_save(&save.codec, &source, Some(&edited), None, &presets).expect("edit save");
        assert!(report.checksum_ok);
        assert!(read_save(&edited, None).expect("reparse edited").checksum_ok());
        let copy = root.join("copy.b");
        copy_state(&save.codec, &source, &edited, &copy, &[15], &[]).expect("copy state");
        assert!(read_save(&copy, None).expect("reparse copied").checksum_ok());
        let mut document = open_save_document(&source, None).expect("open document");
        assert!(!document.name().is_empty());
        document.set_name("Edited Name").expect("set name");
        document.set_money(document.money().saturating_add(1)).expect("set money");
        let derived = root.join("derived.b");
        let derived_report = document.write_derived(&derived).expect("write derived");
        assert!(!derived_report.changes.is_empty());
        let reopened = open_save_document(&derived, None).expect("reopen derived");
        assert_eq!(reopened.name(), "Edited Name");
        fs::remove_dir_all(&root).expect("remove fixture root");
    }
}
