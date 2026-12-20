//! Compatibility facade for the extracted GTA SA save codec crate.
//!
//! Save parsing, field enumeration, presets, state copying and editing live
//! in `sa-mod-manager-gta-sa-save`; this module maps the codec error type onto
//! the manager's `AppError` and supplies the manager's default backup folder.

use crate::prelude::*;

#[cfg(feature = "gta-sa-save")]
pub(crate) use sa_mod_manager_gta_sa_save::{
    CopyReport, EditChange, EditReport, FieldEntry, FieldKind, PresetInfo, ResolvedField,
    SaSaveDump, SaSaveFile, SaveBlock, enumerate, preset_list,
};
#[cfg(all(test, feature = "gta-sa-save"))]
pub(crate) use sa_mod_manager_gta_sa_save::sample_save_for_editing;

#[cfg(all(test, feature = "gta-sa-save"))]
mod layout_parity;

#[cfg(not(feature = "gta-sa-save"))]
mod unavailable
{
    use crate::prelude::{Path, Serialize};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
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

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct SaveBlock
    {
        pub(crate) number: usize,
        pub(crate) name: &'static str,
        pub(crate) payload_offset: usize,
        pub(crate) length: usize,
        pub(crate) gap_after: Vec<u8>,
    }

    #[derive(Debug)]
    pub(crate) struct SaSaveFile
    {
        pub(crate) bytes: Vec<u8>,
        pub(crate) blocks: Vec<SaveBlock>,
        pub(crate) padding_start: usize,
        pub(crate) notes: Vec<String>,
    }

    impl SaSaveFile
    {
        pub(crate) fn parse(_bytes: Vec<u8>) -> Result<Self, crate::prelude::AppError>
        {
            return Err(super::unsupported());
        }

        pub(crate) fn payload(&self, _number: usize) -> &[u8]
        {
            return &[];
        }

        pub(crate) fn checksum_ok(&self) -> bool
        {
            return false;
        }

        pub(crate) fn stored_checksum(&self) -> u32
        {
            return 0;
        }
    }

    #[derive(Clone, Debug)]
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
        pub(crate) fn read(&self, _bytes: &[u8]) -> Option<String>
        {
            return None;
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct PresetInfo
    {
        pub(crate) name: &'static str,
        pub(crate) description: &'static str,
    }

    impl Serialize for PresetInfo
    {
        fn serialize<Serializer: serde::Serializer>(
            &self,
            serializer: Serializer,
        ) -> Result<Serializer::Ok, Serializer::Error>
        {
            use serde::ser::SerializeStruct;
            let mut state = serializer.serialize_struct("PresetInfo", 2)?;
            state.serialize_field("name", self.name)?;
            state.serialize_field("description", self.description)?;
            return state.end();
        }
    }

    #[derive(Clone, Debug, Serialize)]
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

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct EditChange
    {
        pub(crate) address: String,
        pub(crate) old: String,
        pub(crate) new: String,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct EditReport
    {
        pub(crate) source: String,
        pub(crate) source_sha256: String,
        pub(crate) output: String,
        pub(crate) output_sha256: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) backup: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) backup_sha256: Option<String>,
        pub(crate) checksum_ok: bool,
        pub(crate) changes: Vec<EditChange>,
        pub(crate) notes: Vec<String>,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct FieldEntry
    {
        pub(crate) address: String,
        pub(crate) value: String,
    }

    #[derive(Clone, Debug, Serialize)]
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

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct ScriptView
    {
        pub(crate) global_bytes: usize,
        pub(crate) global_count: usize,
        pub(crate) scm_size: u32,
        pub(crate) mission_count: u32,
        pub(crate) thread_count: u32,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct PlayerView
    {
        pub(crate) handle: u32,
        pub(crate) model: u32,
        pub(crate) health: f32,
        pub(crate) armor: f32,
        pub(crate) wanted_level: u8,
        pub(crate) chaos: u32,
    }

    #[derive(Clone, Debug, Serialize)]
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

    #[derive(Clone, Debug, Serialize)]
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

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct TagsView
    {
        pub(crate) count: usize,
        pub(crate) alphas: Vec<u8>,
        pub(crate) fully_painted: usize,
        pub(crate) unpainted: usize,
    }

    #[derive(Clone, Debug, Serialize)]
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

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct StuntJumpsView
    {
        pub(crate) count: usize,
        pub(crate) completed: Vec<usize>,
        pub(crate) found: Vec<usize>,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct SaSaveDump
    {
        pub(crate) size: usize,
        pub(crate) checksum_ok: bool,
        pub(crate) stored_checksum: u32,
        pub(crate) additive_checksum: u32,
        pub(crate) padding_start: usize,
        pub(crate) blocks: Vec<SaveBlock>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) header: Option<HeaderView>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) script: Option<ScriptView>,
        pub(crate) players: Vec<PlayerView>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) player_info: Option<PlayerInfoView>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) stats: Option<StatsView>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) tags: Option<TagsView>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) gang_wars: Option<GangWarsView>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) stunt_jumps: Option<StuntJumpsView>,
        pub(crate) notes: Vec<String>,
    }

    pub(crate) fn enumerate(_save: &SaSaveFile) -> Vec<FieldEntry>
    {
        return Vec::new();
    }

    pub(crate) fn preset_list() -> &'static [PresetInfo]
    {
        return &[];
    }

    pub(crate) fn dump_save(_path: &Path) -> Result<SaSaveDump, crate::prelude::AppError>
    {
        return Err(super::unsupported());
    }
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) use self::unavailable::{
    CopyReport, EditChange, EditReport, FieldEntry, FieldKind, PresetInfo, ResolvedField,
    SaSaveDump, SaSaveFile, SaveBlock, enumerate, preset_list,
};

#[cfg(feature = "gta-sa-save")]
fn map_error(error: sa_mod_manager_gta_sa_save::SaveError) -> AppError
{
    return AppError::from(error);
}

#[cfg(feature = "gta-sa-save")]
fn ensure_compiled_save_codec() -> Result<(), AppError>
{
    if !crate::capabilities::compiled_save_codec_declared()
    {
        return Err(AppError::Usage(
            "no loaded package enables the compiled GTA SA save codec".to_string(),
        ));
    }
    return Ok(());
}

#[cfg(not(feature = "gta-sa-save"))]
fn unsupported() -> AppError
{
    return AppError::Usage("GTA SA save support is not available in this build".to_string());
}

#[cfg(feature = "gta-sa-save")]
pub(crate) fn read_save(path: &Path) -> Result<SaSaveFile, AppError>
{
    ensure_compiled_save_codec()?;
    return sa_mod_manager_gta_sa_save::read_save(path).map_err(map_error);
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) fn read_save(_path: &Path) -> Result<SaSaveFile, AppError>
{
    return Err(unsupported());
}

#[cfg(feature = "gta-sa-save")]
pub(crate) fn dump_save(path: &Path) -> Result<SaSaveDump, AppError>
{
    ensure_compiled_save_codec()?;
    return sa_mod_manager_gta_sa_save::dump_save(path).map_err(map_error);
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) fn dump_save(_path: &Path) -> Result<SaSaveDump, AppError>
{
    return Err(unsupported());
}

#[cfg(feature = "gta-sa-save")]
pub(crate) fn resolve(save: &SaSaveFile, address: &str) -> Result<ResolvedField, AppError>
{
    return sa_mod_manager_gta_sa_save::resolve(save, address).map_err(map_error);
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) fn resolve(_save: &SaSaveFile, _address: &str) -> Result<ResolvedField, AppError>
{
    return Err(unsupported());
}

#[cfg(feature = "gta-sa-save")]
pub(crate) fn preset_edits(
    save: &SaSaveFile,
    name: &str,
) -> Result<Vec<(String, String)>, AppError>
{
    ensure_compiled_save_codec()?;
    return sa_mod_manager_gta_sa_save::preset_edits(save, name).map_err(map_error);
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) fn preset_edits(
    _save: &SaSaveFile,
    _name: &str,
) -> Result<Vec<(String, String)>, AppError>
{
    return Err(unsupported());
}

#[cfg(feature = "gta-sa-save")]
pub(crate) fn copy_state(
    source_path: &Path,
    target_path: &Path,
    output_path: &Path,
    blocks: &[usize],
    address_prefixes: &[String],
) -> Result<CopyReport, AppError>
{
    ensure_compiled_save_codec()?;
    return sa_mod_manager_gta_sa_save::copy_state(
        source_path,
        target_path,
        output_path,
        blocks,
        address_prefixes,
    )
    .map_err(map_error);
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) fn copy_state(
    _source_path: &Path,
    _target_path: &Path,
    _output_path: &Path,
    _blocks: &[usize],
    _address_prefixes: &[String],
) -> Result<CopyReport, AppError>
{
    return Err(unsupported());
}

/// Where an in-place backup is kept when the caller does not name a directory.
fn default_backup_directory() -> PathBuf
{
    let base = crate::settings::manager_config_directory()
        .unwrap_or_else(std::env::temp_dir);
    return base.join("save-editor-backups");
}

#[cfg(feature = "gta-sa-save")]
pub(crate) fn edit_save(
    source: &Path,
    output: Option<&Path>,
    backup_dir: Option<&Path>,
    edits: &[(String, String)],
) -> Result<EditReport, AppError>
{
    ensure_compiled_save_codec()?;
    let default_backup = default_backup_directory();
    return sa_mod_manager_gta_sa_save::edit_save(
        source,
        output,
        backup_dir,
        &default_backup,
        edits,
    )
    .map_err(map_error);
}

#[cfg(not(feature = "gta-sa-save"))]
pub(crate) fn edit_save(
    _source: &Path,
    _output: Option<&Path>,
    _backup_dir: Option<&Path>,
    _edits: &[(String, String)],
) -> Result<EditReport, AppError>
{
    return Err(unsupported());
}
