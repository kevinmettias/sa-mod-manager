use super::*;
use crate::prelude::FixtureValue;
use crate::prelude::unix_now;
use crate::editor::copy::copy_state;
use crate::editor::edit::{apply_edits, refresh_checksum};
use crate::editor::address::resolve;
use crate::editor::layout::{CHECKSUM_OFFSET, MARKER, SaSaveFile};
use crate::editor::presets::preset_edits;

fn sample_file(name: &str) -> std::path::PathBuf
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-sa-reproduce-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).fixture("create fixture dir");
    return root;
}

/// Build a fixture variant holding `count` gang tags.
fn fixture_with_tags(count: usize) -> Vec<u8>
{
    let base = super::fixture::sample_save_for_editing();
    let save = SaSaveFile::parse(base).fixture("parse base fixture");
    let mut bytes = Vec::new();
    for (number, entry) in save.blocks.iter().enumerate()
    {
        let mut payload = save.payload(number).to_vec();
        if number == 20
        {
            payload = vec![0u8; 4usize.saturating_add(count)];
            if let Some(head) = payload.get_mut(..4)
            {
                head.copy_from_slice(&u32::try_from(count).unwrap_or_default().to_le_bytes());
            }
            if let Some(body) = payload.get_mut(4..)
            {
                body.fill(200);
            }
        }
        bytes.extend_from_slice(MARKER);
        bytes.extend_from_slice(&payload);
        bytes.extend_from_slice(&entry.gap_after);
    }
    bytes.resize(CHECKSUM_OFFSET.saturating_add(4), 0);
    refresh_checksum(&mut bytes).fixture("refresh fixture checksum");
    return bytes;
}

#[test]
fn bytes_between_two_blocks_are_read_and_written_back_once()
{
    let save = SaSaveFile::parse(super::fixture::sample_save_for_editing()).fixture("parse");
    let first = save.blocks.first().fixture("first block");
    let end = first.payload_offset.saturating_add(first.length);
    let mut bytes = save.bytes.clone();
    bytes.splice(end..end, [7u8, 7, 7, 7]);
    bytes.truncate(save.bytes.len());
    refresh_checksum(&mut bytes).fixture("checksum");

    let with_gap = SaSaveFile::parse(bytes.clone()).fixture("a save with extra bytes between blocks");
    let block = with_gap.blocks.first().fixture("first block");
    assert_eq!(block.length, first.length);
    assert_eq!(block.gap_after, [7, 7, 7, 7]);
    let payload = with_gap.payload(0).to_vec();
    let rebuilt = crate::editor::rebuild::replace_block_payload(&with_gap, 0, &payload).fixture("rebuild");
    assert_eq!(rebuilt.get(..with_gap.padding_start), bytes.get(..with_gap.padding_start));
}

#[test]
fn the_weapons_loadout_uses_the_slot_of_each_weapon()
{
    let mut save = SaSaveFile::parse(super::fixture::sample_save_for_editing()).fixture("parse");
    let loadout = preset_edits(&save, "weapons-loadout").fixture("loadout preset");
    apply_edits(&mut save, &loadout).fixture("apply");
    for (slot, weapon) in [(1, "5"), (2, "24"), (5, "31"), (8, "16")]
    {
        let field = resolve(&save, &format!("player.0.weapon.{slot}.type")).fixture("weapon field");
        assert_eq!(field.read(&save.bytes).as_deref(), Some(weapon), "slot {slot}");
    }
    assert!(!loadout.iter().any(|(address, _)| address.contains(".weapon.0.") || address.contains(".weapon.9.")));
    let not_a_number = [("player.0.health".to_string(), "NaN".to_string())];
    assert!(apply_edits(&mut save, &not_a_number).is_err());
}

#[test]
fn a_preset_never_takes_away_what_the_player_has()
{
    let mut save = SaSaveFile::parse(super::fixture::sample_save_for_editing()).fixture("parse");
    let read = |save: &SaSaveFile, address: &str| return resolve(save, address).ok().and_then(|field| return field.read(&save.bytes));
    let held = [
        ("player.0.armor", "150"),
        ("player.0.health", "40"),
        ("player_info.max_health", "176"),
        ("player_info.max_armor", "100"),
        ("player.0.weapon.2.type", "22"),
        ("player.0.weapon.2.ammo", "9999"),
        ("player.0.weapon.5.type", "30"),
        ("player.0.weapon.5.ammo", "12"),
        ("player.0.weapon.3.type", "0"),
        ("player.0.weapon.3.ammo", "0"),
    ]
    .map(|(address, value)| return (address.to_string(), value.to_string()));
    apply_edits(&mut save, &held).fixture("what the player has");
    for name in ["health-armor", "weapons-loadout"]
    {
        let edits = preset_edits(&save, name).fixture("a preset");
        apply_edits(&mut save, &edits).fixture("apply");
    }
    for (address, value) in [
        ("player.0.armor", "150"),
        ("player.0.health", "176"),
        ("player.0.weapon.2.type", "22"),
        ("player.0.weapon.2.ammo", "9999"),
        ("player.0.weapon.5.type", "30"),
        ("player.0.weapon.5.ammo", "500"),
        ("player.0.weapon.3.type", "27"),
        ("player.0.weapon.3.ammo", "500"),
    ]
    {
        assert_eq!(read(&save, address).as_deref(), Some(value), "{address}");
    }
}

#[test]
fn presets_expand_to_explicit_writes_and_apply()
{
    let fixture = super::fixture::sample_save_for_editing();
    let save = SaSaveFile::parse(fixture).fixture("parse");
    let tags = preset_edits(&save, "tags-complete").fixture("tags preset");
    assert_eq!(tags.len(), 5, "one write per tag");
    assert!(tags.iter().all(|(address, value)| address.starts_with("tags.") && value == "255"));
    let loadout = preset_edits(&save, "weapons-loadout").fixture("loadout preset");
    assert_eq!(loadout.len(), 16, "two writes for each of the slots 1 to 8");
    let jumps = preset_edits(&save, "stunt-jumps-complete").fixture("jumps preset");
    assert_eq!(jumps.len(), 6, "completed and found for both jumps, and the two counts");
    let expected = |address: &str, value: &str| return (address.to_string(), value.to_string());
    assert!(jumps.contains(&expected("stats.int.25", "2")), "two jumps are done");
    let horseshoes = preset_edits(&save, "horseshoes-complete").fixture("horseshoes preset");
    assert_eq!(
        horseshoes,
        vec![expected("pickup.1.type", "0"), expected("pickup.1.flags", "9"), expected("stats.int.121", "1")]
    );
    let oysters = preset_edits(&save, "oysters-complete").fixture("oysters preset");
    assert_eq!(oysters.first(), Some(&expected("pickup.2.type", "0")));
    let snapshots = preset_edits(&save, "snapshots-complete").fixture("snapshots preset");
    assert_eq!(snapshots.last(), Some(&expected("stats.int.111", "1")));
    assert!(preset_edits(&save, "no-such-preset").is_err());
    let mut edited = SaSaveFile::parse(sample_for_presets()).fixture("parse editable");
    let clear = preset_edits(&edited, "tags-clear").fixture("clear");
    apply_edits(&mut edited, &clear).fixture("apply clear");
    let rich = preset_edits(&edited, "money-rich").fixture("rich");
    apply_edits(&mut edited, &rich).fixture("apply rich");
    let wanted = preset_edits(&edited, "wanted-clear").fixture("wanted");
    apply_edits(&mut edited, &wanted).fixture("apply wanted");
    let taken = preset_edits(&edited, "horseshoes-complete").fixture("horseshoes");
    apply_edits(&mut edited, &taken).fixture("apply horseshoes");
    assert_eq!(preset_edits(&edited, "horseshoes-complete").fixture("a complete collection"), Vec::new());
    assert!(edited.checksum_ok());
    assert_eq!(resolve(&edited, "tags.0").ok().and_then(|f| f.read(&edited.bytes)), Some("0".to_string()));
    assert_eq!(resolve(&edited, "player_info.money").ok().and_then(|f| f.read(&edited.bytes)), Some("999999999".to_string()));
    assert_eq!(resolve(&edited, "player.0.wanted_level").ok().and_then(|f| f.read(&edited.bytes)), Some("0".to_string()));
}

fn sample_for_presets() -> Vec<u8>
{
    return super::fixture::sample_save_for_editing();
}

#[test]
fn copy_state_copies_a_block_and_named_prefix_into_a_new_file()
{
    let root = sample_file("copy");
    let source = root.join("source.b");
    let target = root.join("target.b");
    let output = root.join("output.b");
    let fixture = super::fixture::sample_save_for_editing();
    std::fs::write(&source, &fixture).fixture("write source");
    let mut target_save = SaSaveFile::parse(fixture.clone()).fixture("parse target");
    apply_edits(
        &mut target_save,
        &[
            ("player_info.money".to_string(), "1".to_string()),
            ("header.weather".to_string(), "3".to_string()),
        ],
    )
    .fixture("edit target");
    std::fs::write(&target, &target_save.bytes).fixture("write target");
    let report = copy_state(
        &source,
        &target,
        &output,
        &[],
        &["player_info".to_string()],
    )
    .fixture("copy prefix");
    assert!(report.checksum_ok);
    let copied = SaSaveFile::parse(std::fs::read(&output).fixture("read output")).fixture("parse output");
    assert_eq!(resolve(&copied, "player_info.money").ok().and_then(|f| f.read(&copied.bytes)), Some("123456".to_string()), "the prefix copy replaced money");
    assert_eq!(resolve(&copied, "header.weather").ok().and_then(|f| f.read(&copied.bytes)), Some("3".to_string()), "fields outside the prefix are untouched");
    let target_after = SaSaveFile::parse(std::fs::read(&target).fixture("read target")).fixture("parse target after");
    assert_eq!(resolve(&target_after, "player_info.money").ok().and_then(|f| f.read(&target_after.bytes)), Some("1".to_string()), "the target file is not modified");
    assert!(copy_state(&source, &target, &source, &[15], &[]).is_err(), "writing over the source is refused");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn copy_state_rebuilds_the_layout_when_a_variable_block_changes_length()
{
    let root = sample_file("resize");
    let source = root.join("source.b");
    let target = root.join("target.b");
    let output = root.join("output.b");
    std::fs::write(&source, super::fixture::sample_save_for_editing()).fixture("write source");
    std::fs::write(&target, fixture_with_tags(3)).fixture("write target");
    let report = copy_state(&source, &target, &output, &[20], &[]).fixture("copy resized block");
    assert!(report.checksum_ok);
    assert!(report.notes.iter().any(|note| note.contains("changed length")), "the rebuild is reported: {:?}", report.notes);
    let copied = SaSaveFile::parse(std::fs::read(&output).fixture("read output")).fixture("parse output");
    assert_eq!(copied.payload(20).len(), 4 + 5, "the output carries the five source tags");
    assert_eq!(resolve(&copied, "tags.4").ok().and_then(|f| f.read(&copied.bytes)), Some("136".to_string()));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn count_edits_resize_tags_and_stunt_jumps_then_fill_new_entries()
{
    let fixture = super::fixture::sample_save_for_editing();
    let mut save = SaSaveFile::parse(fixture).fixture("parse");
    apply_edits(
        &mut save,
        &[
            ("tags.count".to_string(), "8".to_string()),
            ("tags.7".to_string(), "255".to_string()),
        ],
    )
    .fixture("grow tags");
    assert!(save.checksum_ok());
    assert_eq!(save.blocks.len(), layout::BLOCK_COUNT, "every block stays locatable after the resize");
    assert_eq!(resolve(&save, "tags.count").ok().and_then(|f| f.read(&save.bytes)), Some("8".to_string()));
    assert_eq!(resolve(&save, "tags.4").ok().and_then(|f| f.read(&save.bytes)), Some("136".to_string()), "existing tag bytes survive the growth");
    assert_eq!(resolve(&save, "tags.7").ok().and_then(|f| f.read(&save.bytes)), Some("255".to_string()), "the new entry is written in the same batch");
    apply_edits(&mut save, &[("tags.count".to_string(), "2".to_string())]).fixture("shrink tags");
    assert!(save.checksum_ok());
    assert!(resolve(&save, "tags.2").is_err(), "entries past the new count no longer resolve");
    assert_eq!(resolve(&save, "tags.1").ok().and_then(|f| f.read(&save.bytes)), Some("0".to_string()));
    assert!(apply_edits(&mut save, &[("tags.count".to_string(), "5000".to_string())]).is_err());
    apply_edits(
        &mut save,
        &[
            ("stunt_jump.count".to_string(), "4".to_string()),
            ("stunt_jump.3.completed".to_string(), "true".to_string()),
        ],
    )
    .fixture("grow jumps");
    assert!(save.checksum_ok());
    assert_eq!(resolve(&save, "stunt_jump.count").ok().and_then(|f| f.read(&save.bytes)), Some("4".to_string()));
    assert_eq!(resolve(&save, "stunt_jump.0.completed").ok().and_then(|f| f.read(&save.bytes)), Some("true".to_string()));
    assert_eq!(resolve(&save, "stunt_jump.3.completed").ok().and_then(|f| f.read(&save.bytes)), Some("true".to_string()));
}

#[test]
fn count_edits_resize_car_generators_paths_and_after_death_starts()
{
    let fixture = super::fixture::sample_save_for_editing();
    let mut save = SaSaveFile::parse(fixture).fixture("parse");
    let edits = [
        ("car_generator.count", "2"),
        ("car_generator.1.model", "411"),
        ("path.count", "1"),
        ("path.0.x1", "1.25"),
        ("game_logic.count", "2"),
        ("game_logic.after_death.1.x", "3.5"),
    ]
    .iter()
    .map(|(address, value)| (address.to_string(), value.to_string()))
    .collect::<Vec<_>>();
    apply_edits(&mut save, &edits).fixture("grow variable blocks");
    assert!(save.checksum_ok());
    assert_eq!(save.blocks.len(), layout::BLOCK_COUNT);
    let expect = |address: &str, value: &str| {
        let read = resolve(&save, address).ok().and_then(|field| field.read(&save.bytes));
        assert_eq!(read.as_deref(), Some(value), "{address}");
    };
    expect("car_generator.count", "2");
    expect("car_generator.1.model", "411");
    expect("path.count", "1");
    expect("path.0.x1", "1.25");
    expect("game_logic.count", "2");
    expect("game_logic.after_death.1.x", "3.5");
    assert!(apply_edits(&mut save, &[("car_generator.count".to_string(), "501".to_string())]).is_err());
    assert!(resolve(&save, "car_generator.2.model").is_err());
}

#[test]
fn every_enumerated_address_resolves_and_family_fields_edit()
{
    let fixture = super::fixture::sample_save_for_editing();
    let mut save = SaSaveFile::parse(fixture).fixture("parse");
    let fields = enumerate(&save);
    assert!(fields.len() > 1000, "the fixture enumerates all family fields");
    for entry in &fields
    {
        assert!(resolve(&save, &entry.address).is_ok(), "{}", entry.address);
    }
    let edits = [
        ("garage.free_resprays", "2"),
        ("garage.0.name", "Hideout"),
        ("garage.0.car.0.radio_station", "5"),
        ("stored_car.1.mod.0", "1001"),
        ("pickup.0.model", "352"),
        ("pickup.0.flags", "1"),
        ("blip.0.icon_id", "21"),
        ("zone.fog.0", "1"),
        ("gang.0.weapon_a", "23"),
        ("set_piece.0.trigger_type", "3"),
        ("ped_relationship.0.respect", "7"),
        ("ipl.flag.0", "1"),
        ("shopping.flag.0", "1"),
        ("radio.flag.0", "1"),
        ("radio.updated_month", "12"),
        ("marker.0.exists", "1"),
        ("marker.0.x", "1.5"),
        ("player_info.hidden_packages_left", "5"),
        ("player.0.x", "10.5"),
        ("script.max_mission_size", "100"),
        ("restart.override.enabled", "true"),
    ];
    let batch: Vec<(String, String)> = edits
        .iter()
        .map(|(address, value)| (address.to_string(), value.to_string()))
        .collect();
    apply_edits(&mut save, &batch).fixture("apply family edits");
    assert!(save.checksum_ok());
    let expect = |address: &str, value: &str| {
        let read = resolve(&save, address).ok().and_then(|field| field.read(&save.bytes));
        assert_eq!(read.as_deref(), Some(value), "{address}");
    };
    expect("garage.0.name", "Hideout");
    expect("stored_car.0.radio_station", "5");
    expect("stored_car.1.mod.0", "1001");
    expect("pickup.0.model", "352");
    expect("zone.fog.0", "1");
    expect("set_piece.0.trigger_type", "3");
    expect("ped_relationship.0.respect", "7");
    expect("ipl.flag.0", "1");
    expect("shopping.flag.0", "1");
    expect("radio.updated_month", "12");
    expect("marker.0.x", "1.5");
    expect("player_info.hidden_packages_left", "5");
    expect("player.0.x", "10.5");
    expect("script.max_mission_size", "100");
    expect("restart.override.enabled", "true");
    for bad in [
        "car_generator.0.model",
        "zone.info.0.name",
        "enex.record.0.source",
        "stored_car.80.model",
        "garage.50.type",
        "pickup.620.model",
        "numberplate.0.handle",
    ]
    {
        assert!(resolve(&save, bad).is_err(), "{bad} should not resolve");
    }
}
