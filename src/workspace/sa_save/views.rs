//! Typed views over the blocks a save editor works with.
//!
//! The views are read-only projections: they borrow nothing and copy the values
//! out of the block payload, so they can be serialized for the CLI or shown in
//! the UI while the original bytes stay untouched.

use crate::prelude::*;

use super::layout::{SaSaveFile, read_f32, read_u16, read_u32};

/// Version and world-clock fields from block 0.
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

impl HeaderView
{
    pub(crate) fn read(save: &SaSaveFile) -> Option<Self>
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
            money_drop_enabled: payload.get(0xEE).copied().unwrap_or_default() != 0,
        });
    }
}

/// Script metadata from block 1's section.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ScriptView
{
    pub(crate) global_bytes: usize,
    pub(crate) global_count: usize,
    pub(crate) scm_size: u32,
    pub(crate) mission_count: u32,
    pub(crate) thread_count: u32,
}

impl ScriptView
{
    pub(crate) fn read(save: &SaSaveFile) -> Option<Self>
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

/// Player info block 15.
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

impl PlayerInfoView
{
    pub(crate) fn read(save: &SaSaveFile) -> Option<Self>
    {
        let payload = save.payload(15);
        let money = i64::from(read_u32(payload, 4)? as i32);
        let byte = |offset: usize| payload.get(offset).copied().unwrap_or_default() != 0;
        return Some(Self {
            money,
            money_on_screen: read_u32(payload, 0x10)?,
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

impl StatsView
{
    pub(crate) fn read(save: &SaSaveFile) -> Option<Self>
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
#[derive(Clone, Debug, Serialize)]
pub(crate) struct TagsView
{
    pub(crate) count: usize,
    pub(crate) alphas: Vec<u8>,
    pub(crate) fully_painted: usize,
    pub(crate) unpainted: usize,
}

impl TagsView
{
    pub(crate) fn read(save: &SaSaveFile) -> Option<Self>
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

impl GangWarsView
{
    pub(crate) fn read(save: &SaSaveFile) -> Option<Self>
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
#[derive(Clone, Debug, Serialize)]
pub(crate) struct StuntJumpsView
{
    pub(crate) count: usize,
    pub(crate) completed: Vec<usize>,
    pub(crate) found: Vec<usize>,
}

impl StuntJumpsView
{
    pub(crate) fn read(save: &SaSaveFile) -> Option<Self>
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
pub(crate) struct SaSaveDump
{
    pub(crate) size: usize,
    pub(crate) checksum_ok: bool,
    pub(crate) stored_checksum: u32,
    pub(crate) additive_checksum: u32,
    pub(crate) padding_start: usize,
    pub(crate) blocks: Vec<super::layout::SaveBlock>,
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

impl SaSaveDump
{
    pub(crate) fn read(save: &SaSaveFile) -> Self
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
