//! Typed views over the blocks a save editor works with.
//!
//! The views are read-only projections: they borrow nothing and copy the values
//! out of the block payload, so they can be serialized for the CLI or shown in
//! the UI while the original bytes stay untouched.

use crate::prelude::*;

use super::layout::{SaSaveFile, read_f32, read_u16, read_u32};

/// Version and world-clock fields from block 0.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeaderView
{
    pub version: u32,
    pub version_bytes: String,
    pub save_name: String,
    pub weather: u16,
    pub hour: u8,
    pub minute: u8,
    pub month: u8,
    pub day: u8,
    pub game_speed: f32,
    pub has_ever_cheated: bool,
    pub riot_mode: bool,
    pub max_wanted_level: u32,
    /// Whether the edition shows blood; not in the German one.
    pub gore: bool,
}

impl HeaderView
{
    pub fn read(save: &SaSaveFile) -> Option<Self>
    {
        let payload = save.payload(0);
        let version = read_u32(payload, 0)?;
        let raw = payload.get(4..104)?;
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
        let name = String::from_utf8_lossy(raw.get(..end)?).trim().to_string();
        return Some(Self {
            version,
            version_bytes: format!(
                "{:02x} {:02x} {:02x} {:02x}",
                payload.get(0).copied().unwrap_or_default(),
                payload.get(1).copied().unwrap_or_default(),
                payload.get(2).copied().unwrap_or_default(),
                payload.get(3).copied().unwrap_or_default()
            ),
            save_name: name,
            weather: read_u16(payload, 0xAA).unwrap_or_default(),
            hour: payload.get(0x86).copied().unwrap_or_default(),
            minute: payload.get(0x87).copied().unwrap_or_default(),
            month: payload.get(0x84).copied().unwrap_or_default(),
            day: payload.get(0x85).copied().unwrap_or_default(),
            game_speed: read_f32(payload, 0x98).unwrap_or_default(),
            has_ever_cheated: payload.get(0x90).copied().unwrap_or_default() != 0,
            riot_mode: payload.get(0xE0).copied().unwrap_or_default() != 0,
            max_wanted_level: read_u32(payload, 0xE4).unwrap_or_default(),
            gore: payload.get(0xEE).copied().unwrap_or_default() != 0,
        });
    }
}

/// Script metadata from block 1's section.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScriptView
{
    pub global_bytes: usize,
    pub global_count: usize,
    pub scm_size: u32,
    pub mission_count: u32,
    pub thread_count: u32,
}

impl ScriptView
{
    pub fn read(save: &SaSaveFile) -> Option<Self>
    {
        let payload = save.payload(1);
        let globals = usize::try_from(read_u32(payload, 0)?).ok()?;
        let section = 4usize.checked_add(globals)?;
        let scm_size = read_u32(payload, section.checked_add(0x8F2)?)?;
        let mission_count = read_u32(payload, section.checked_add(0x8FA)?)?;
        let thread_count = read_u32(payload, section.checked_add(0x902)?)?;
        return Some(Self {
            global_bytes: globals,
            global_count: globals / 4,
            scm_size,
            mission_count,
            thread_count,
        });
    }
}

/// One player's editable state from block 2.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerView
{
    pub handle: u32,
    pub model: u32,
    pub health: f32,
    pub armor: f32,
    pub wanted_level: u8,
    pub chaos: u32,
}

/// Player info block 15.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerInfoView
{
    pub money: i64,
    pub money_on_screen: i64,
    pub wasted_or_busted: bool,
    pub infinite_run: bool,
    pub fast_reload: bool,
    pub fireproof: bool,
    pub max_health: u8,
    pub max_armor: u8,
    pub free_busted: bool,
    pub free_wasted: bool,
    pub driveby: bool,
}

impl PlayerInfoView
{
    pub fn read(save: &SaSaveFile) -> Option<Self>
    {
        let payload = save.payload(15);
        let money = i64::from(read_u32(payload, 4)? as i32);
        let byte = |offset: usize| payload.get(offset).copied().unwrap_or_default() != 0;
        return Some(Self {
            money,
            money_on_screen: i64::from(read_u32(payload, 0x10)? as i32),
            wasted_or_busted: byte(0x0A),
            infinite_run: byte(0x20),
            fast_reload: byte(0x21),
            fireproof: byte(0x22),
            max_health: payload.get(0x23).copied().unwrap_or_default(),
            max_armor: payload.get(0x24).copied().unwrap_or_default(),
            free_busted: byte(0x25),
            free_wasted: byte(0x26),
            driveby: byte(0x27),
        });
    }
}

/// Block 16: statistics and counters.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StatsView
{
    pub float_stats: Vec<f32>,
    pub int_stats: Vec<u32>,
    pub peds_killed: Vec<u32>,
    pub last_mission: String,
    pub radio_play_counts: Vec<u32>,
    pub mission_attempts: Vec<u32>,
    pub stat_messages: Vec<u8>,
}

impl StatsView
{
    pub fn read(save: &SaSaveFile) -> Option<Self>
    {
        let payload = save.payload(16);
        let floats = (0usize..82)
            .map(|index| read_f32(payload, index.checked_mul(4)?))
            .collect::<Option<Vec<_>>>()?;
        let ints = (0usize..223)
            .map(|index| read_u32(payload, index.checked_mul(4)?.checked_add(0x148)?))
            .collect::<Option<Vec<_>>>()?;
        let peds = (0usize..32)
            .map(|index| read_u32(payload, index.checked_mul(4)?.checked_add(0x4C4)?))
            .collect::<Option<Vec<_>>>()?;
        let raw = payload.get(0x544..0x54C)?;
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
        let last_mission = String::from_utf8_lossy(raw.get(..end)?).trim().to_string();
        let radio = (0usize..14)
            .map(|index| read_u32(payload, index.checked_mul(4)?.checked_add(0x54C)?))
            .collect::<Option<Vec<_>>>()?;
        let attempts = (0usize..100)
            .map(|index| read_u32(payload, index.checked_mul(4)?.checked_add(0x584)?))
            .collect::<Option<Vec<_>>>()?;
        let messages = payload.get(0x714..0x794)?.to_vec();
        return Some(Self {
            float_stats: floats,
            int_stats: ints,
            peds_killed: peds,
            last_mission,
            radio_play_counts: radio,
            mission_attempts: attempts,
            stat_messages: messages,
        });
    }
}

/// Block 20: gang-tag paint alphas.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TagsView
{
    pub count: usize,
    pub alphas: Vec<u8>,
    pub fully_painted: usize,
    pub unpainted: usize,
}

impl TagsView
{
    pub fn read(save: &SaSaveFile) -> Option<Self>
    {
        let payload = save.payload(20);
        let count = usize::try_from(read_u32(payload, 0)?).ok()?;
        let alphas = payload.get(4..4usize.checked_add(count)?)?.to_vec();
        return Some(Self {
            count,
            fully_painted: alphas.iter().filter(|alpha| **alpha == 0xFF).count(),
            unpainted: alphas.iter().filter(|alpha| **alpha == 0).count(),
            alphas,
        });
    }
}

/// Block 23: gang-war state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GangWarsView
{
    pub enabled: bool,
    pub stage: u32,
    pub attack_gang: u32,
    pub second_gang: u32,
    pub strength: u32,
    pub previous_territories: f32,
    pub current_territories: f32,
}

impl GangWarsView
{
    pub fn read(save: &SaSaveFile) -> Option<Self>
    {
        let payload = save.payload(23);
        return Some(Self {
            enabled: payload.get(4).copied().unwrap_or_default() != 0,
            stage: read_u32(payload, 8)?,
            attack_gang: read_u32(payload, 0x24)?,
            second_gang: read_u32(payload, 0x28)?,
            strength: read_u32(payload, 0x2C)?,
            previous_territories: read_f32(payload, 0x54)?,
            current_territories: read_f32(payload, 0x58)?,
        });
    }
}

/// Block 24: unique stunt jumps.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StuntJumpsView
{
    pub count: usize,
    pub completed: Vec<usize>,
    pub found: Vec<usize>,
}

impl StuntJumpsView
{
    pub fn read(save: &SaSaveFile) -> Option<Self>
    {
        let payload = save.payload(24);
        let count = usize::try_from(read_u32(payload, 0)?).ok()?;
        let mut completed = Vec::new();
        let mut found = Vec::new();
        for index in 0..count
        {
            let base = 4usize.checked_add(index.checked_mul(0x44)?)?;
            if payload.get(base.checked_add(0x40)?).copied().unwrap_or_default() != 0
            {
                completed.push(index);
            }
            if payload.get(base.checked_add(0x41)?).copied().unwrap_or_default() != 0
            {
                found.push(index);
            }
        }
        return Some(Self {
            count,
            completed,
            found,
        });
    }
}

/// The typed projection a dump command prints.
#[derive(Clone, Debug, Serialize)]
pub struct SaSaveDump
{
    pub size: usize,
    pub checksum_ok: bool,
    pub stored_checksum: u32,
    pub additive_checksum: u32,
    pub padding_start: usize,
    pub blocks: Vec<super::layout::SaveBlock>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<HeaderView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<ScriptView>,
    pub players: Vec<PlayerView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_info: Option<PlayerInfoView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<StatsView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<TagsView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gang_wars: Option<GangWarsView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stunt_jumps: Option<StuntJumpsView>,
    pub notes: Vec<String>,
}

impl SaSaveDump
{
    pub fn read(save: &SaSaveFile) -> Self
    {
        let players = read_players(save);
        return Self {
            size: save.bytes.len(),
            checksum_ok: save.checksum_ok(),
            stored_checksum: save.stored_checksum(),
            additive_checksum: super::layout::additive_checksum(&save.bytes),
            padding_start: save.padding_start,
            blocks: save.blocks.clone(),
            header: HeaderView::read(save),
            script: ScriptView::read(save),
            players,
            player_info: PlayerInfoView::read(save),
            stats: StatsView::read(save),
            tags: TagsView::read(save),
            gang_wars: GangWarsView::read(save),
            stunt_jumps: StuntJumpsView::read(save),
            notes: save.notes.clone(),
        };
    }
}

fn read_players(save: &SaSaveFile) -> Vec<PlayerView>
{
    let payload = save.payload(2);
    let Some(count) = read_u32(payload, 0).and_then(|value| usize::try_from(value).ok()) else {
        return Vec::new();
    };
    let mut players = Vec::new();
    for index in 0..count
    {
        let Some(base) = index
            .checked_mul(0x224)
            .and_then(|offset| offset.checked_add(4))
        else {
            break;
        };
        let Some(handle) = read_u32(payload, base) else {
            break;
        };
        players.push(PlayerView {
            handle,
            model: read_u32(payload, base.checked_add(4).unwrap_or(base)).unwrap_or_default(),
            health: read_f32(payload, base.checked_add(0x1C).unwrap_or(base)).unwrap_or_default(),
            armor: read_f32(payload, base.checked_add(0x20).unwrap_or(base)).unwrap_or_default(),
            wanted_level: payload.get(base.saturating_add(0x1A4)).copied().unwrap_or_default(),
            chaos: read_u32(payload, base.checked_add(0x1A0).unwrap_or(base)).unwrap_or_default(),
        });
    }
    return players;
}
