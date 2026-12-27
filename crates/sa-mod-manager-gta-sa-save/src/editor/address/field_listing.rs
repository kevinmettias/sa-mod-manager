//! Every named editable field with its current value, for the dump, diff and editor listings.

use super::super::families;
use super::super::garages;
use super::super::layout::{SaSaveFile, read_u32};
use super::super::world;
use super::{ResolvedField, Serialize, resolve};

/// A named field for dump/diff listing: address and value display.
#[derive(Clone, Debug, Serialize)]
pub struct FieldEntry
{
    pub address: String,
    pub value: String,
}

fn push_field(save: &SaSaveFile, out: &mut Vec<ResolvedField>, address: &str)
{
    if let Ok(field) = resolve(save, address)
    {
        out.push(field);
    }
}

/// Every named editable field with its current value.
pub fn enumerate(save: &SaSaveFile) -> Vec<FieldEntry>
{
    return list_fields(save)
        .into_iter()
        .filter_map(|field| {
            let value = field.read(&save.bytes)?;
            return Some(FieldEntry { address: field.address, value });
        })
        .collect();
}

/// Every named editable field and where it is.
pub fn list_fields(save: &SaSaveFile) -> Vec<ResolvedField>
{
    let mut out = Vec::new();
    for name in [
        "version", "name", "hour", "minute", "month", "day", "weather", "previous_weather",
        "forced_weather", "weather_interpolation", "weather_type", "rain", "vehicle_camera",
        "onfoot_camera", "interior", "extra_color", "extra_color_toggle",
        "extra_color_interpolation", "extra_color_weather", "water_configuration",
        "is_french", "is_german", "censor_flag", "system_year", "system_month",
        "system_day_of_week", "system_day", "system_hour", "system_minute", "system_second",
        "system_millisecond", "target_marker_handle", "vehicle_steal_help_shown",
        "taxis_have_nitro", "prostitutes_pay", "game_speed", "max_wanted_level", "riot_mode",
        "has_cheated", "money_drop", "in_game_minute_ms", "weather_timer", "global_timer",
        "frames",
    ]
    {
        push_field(save, &mut out, &format!("header.{name}"));
    }
    for name in [
        "scm_size", "max_mission_size", "mission_count", "highest_mission_local",
        "thread_count", "on_mission_flag_offset", "last_mission_passed_time",
    ]
    {
        push_field(save, &mut out, &format!("script.{name}"));
    }
    let globals_bytes = read_u32(save.payload(1), 0).unwrap_or_default();
    let section = usize::try_from(globals_bytes)
        .unwrap_or_default()
        .saturating_add(4);
    let thread_count = usize::try_from(
        read_u32(save.payload(1), section.saturating_add(0x902)).unwrap_or_default(),
    )
    .unwrap_or_default()
    .min(
        save.payload(1)
            .len()
            .saturating_sub(section)
            .saturating_sub(0x906)
            / 0x106,
    );
    for which in 0..thread_count
    {
        for name in [
            "handle", "name", "base", "ip", "active", "if_result", "mission_cleanup",
            "is_external", "overrides_text_box", "attach_type", "wakeup_time", "is_mission",
        ]
        {
            push_field(save, &mut out, &format!("script.thread.{which}.{name}"));
        }
    }
    let players = read_u32(save.payload(2), 0).unwrap_or_default();
    for which in 0..players
    {
        for name in [
            "handle", "model", "ped_type", "x", "y", "z", "health", "armor", "ped_ref",
            "current_weapon_slot", "fighting_style", "wanted_level", "chaos",
        ]
        {
            push_field(save, &mut out, &format!("player.{which}.{name}"));
        }
        for slot in 0..13
        {
            push_field(save, &mut out, &format!("player.{which}.weapon.{slot}.type"));
            push_field(save, &mut out, &format!("player.{which}.weapon.{slot}.ammo"));
        }
    }
    for name in [
        "money", "money_on_screen", "hidden_packages_left", "hidden_packages_total",
        "wasted_or_busted", "infinite_run", "fast_reload", "fireproof", "max_health",
        "max_armor", "free_busted", "free_wasted", "driveby",
    ]
    {
        push_field(save, &mut out, &format!("player_info.{name}"));
    }
    for (prefix, count) in [
        ("stats.float", 82usize),
        ("stats.int", 223),
        ("stats.peds_killed", 32),
        ("stats.radio_plays", 14),
        ("stats.mission_attempts", 100),
        ("stats.stat_message", 128),
    ]
    {
        for which in 0..count
        {
            push_field(save, &mut out, &format!("{prefix}.{which}"));
        }
    }
    push_field(save, &mut out, "stats_last_mission");
    push_field(save, &mut out, "tags.count");
    let tags = read_u32(save.payload(20), 0).unwrap_or_default();
    for which in 0..tags
    {
        push_field(save, &mut out, &format!("tags.{which}"));
    }
    let globals = read_u32(save.payload(1), 0).unwrap_or_default() / 4;
    for which in 0..globals
    {
        push_field(save, &mut out, &format!("script.global.{which}"));
    }
    for name in [
        "enabled", "stage", "last_stage_time", "warzone_pop_index", "warzone_info_index",
        "x", "y", "z", "attack_gang", "second_gang", "strength", "unknown_time",
        "hood_attack_stage", "next_attack_timer", "warzone_center_x", "warzone_center_y",
        "warzone_center_z", "hood_attack_timeout", "hood_attack_marker", "unknown_byte",
        "previous_territories", "current_territories",
    ]
    {
        push_field(save, &mut out, &format!("gang_wars.{name}"));
    }
    push_field(save, &mut out, "stunt_jump.count");
    let jumps = read_u32(save.payload(24), 0).unwrap_or_default();
    for which in 0..jumps
    {
        for name in ["completed", "found", "reward"]
        {
            push_field(save, &mut out, &format!("stunt_jump.{which}.{name}"));
        }
    }
    let mut extra = Vec::new();
    garages::enumerate(save, &mut extra);
    world::enumerate(save, &mut extra);
    families::enumerate(save, &mut extra);
    for address in &extra
    {
        push_field(save, &mut out, address);
    }
    return out;
}
