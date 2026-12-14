//! Reading a GTA San Andreas save into typed blocks.
//!
//! [`layout`] walks the documented PC block table and verifies every marker;
//! [`views`] projects the blocks a save editor exposes as typed values. The
//! eventual editor writes through this module so a derived or in-place edit
//! keeps the untouched bytes, the padding and the additive checksum intact.

pub(crate) mod address;
pub(crate) mod copy;
pub(crate) mod edit;
pub(crate) mod families;
pub(crate) mod garages;
pub(crate) mod layout;
pub(crate) mod presets;
pub(crate) mod rebuild;
pub(crate) mod schema;
pub(crate) mod views;
pub(crate) mod world;

use crate::prelude::*;
use std::path::Path;

pub(crate) use address::{FieldEntry, FieldKind, enumerate, resolve};
pub(crate) use copy::copy_state;
pub(crate) use edit::edit_save;
pub(crate) use presets::{preset_edits, preset_list};
pub(crate) use layout::SaSaveFile;
pub(crate) use views::SaSaveDump;

/// Read and frame one save file from disk.
pub(crate) fn read_save(path: &Path) -> Result<SaSaveFile, AppError>
{
    let bytes = fs::read(path)
        .with_context(|| format!("read save file {}", path.display()))?;
    return SaSaveFile::parse(bytes);
}

/// Read a save and produce the typed dump used by the CLI and UI.
pub(crate) fn dump_save(path: &Path) -> Result<SaSaveDump, AppError>
{
    let save = read_save(path)?;
    return Ok(SaSaveDump::read(&save));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    const SAMPLE_VERSION: u32 = 0x35DA_1E75;
    const SAMPLE_TAG_COUNT: usize = 5;

    fn block_bytes(number: usize, payload: Vec<u8>) -> Vec<u8>
    {
        let mut bytes = b"BLOCK".to_vec();
        bytes.extend_from_slice(&payload);
        let _ = number;
        return bytes;
    }

    fn payload_with_len(len: usize) -> Vec<u8>
    {
        return vec![0u8; len];
    }

    fn put_u32(payload: &mut [u8], offset: usize, value: u32)
    {
        let Some(slot) = payload.get_mut(offset..offset.saturating_add(4)) else {
            return;
        };
        slot.copy_from_slice(&value.to_le_bytes());
    }

    fn put_f32(payload: &mut [u8], offset: usize, value: f32)
    {
        put_u32(payload, offset, value.to_bits());
    }

    /// Build a structurally valid save with a few recognizable values.
    pub(super) fn sample_save_for_editing() -> Vec<u8>
    {
        return sample_save();
    }

    fn sample_save() -> Vec<u8>
    {
        let mut bytes = Vec::new();
        // 0: header
        let mut header = payload_with_len(0x138);
        put_u32(&mut header, 0, SAMPLE_VERSION);
        let name = b"Editor Fixture";
        if let Some(slot) = header.get_mut(4..4 + name.len())
        {
            slot.copy_from_slice(name);
        }
        put_u16(&mut header, 0xAA, 11);
        put_u32(&mut header, 0xE4, 6);
        bytes.extend(block_bytes(0, header));
        // 1: script (no globals, no threads)
        let mut script = payload_with_len(0x90A);
        put_u32(&mut script, 0, 0);
        put_u32(&mut script, 4 + 0x8F2, 1234);
        put_u32(&mut script, 4 + 0x8FA, 7);
        put_u32(&mut script, 4 + 0x902, 0);
        bytes.extend(block_bytes(1, script));
        // 2: one player, no objects
        let mut players = payload_with_len(4 + 0x224 + 4);
        put_u32(&mut players, 0, 1);
        put_u32(&mut players, 4, 42);
        put_u32(&mut players, 4 + 4, 299);
        put_f32(&mut players, 4 + 0x1C, 150.0);
        put_f32(&mut players, 4 + 0x20, 50.0);
        if let Some(slot) = players.get_mut(4 + 0x1A4) {
            *slot = 2;
        }
        put_u32(&mut players, 4 + 0x1A0, 9);
        bytes.extend(block_bytes(2, players));
        // 3: garages, fixed
        bytes.extend(block_bytes(3, payload_with_len(0x23C7)));
        // 4: no after-death starts
        bytes.extend(block_bytes(4, payload_with_len(0x0B)));
        // 5: no paths
        let mut paths = payload_with_len(4);
        put_u32(&mut paths, 0, 0);
        bytes.extend(block_bytes(5, paths));
        // 6: pickups, fixed
        bytes.extend(block_bytes(6, payload_with_len(0x4DD3)));
        // 7: empty
        bytes.extend(block_bytes(7, Vec::new()));
        // 8: no restarts, fixed override
        bytes.extend(block_bytes(8, payload_with_len(2 + 2 + 0x37)));
        // 9: radar blips, fixed
        bytes.extend(block_bytes(9, payload_with_len(0x1B58)));
        // 10: zero zone entries
        let mut zones = payload_with_len(10 + 100 + 4);
        put_u32(&mut zones, 0, 0);
        bytes.extend(block_bytes(10, zones));
        // 11: gangs, fixed
        bytes.extend(block_bytes(11, payload_with_len(0xA0)));
        // 12: no generators, numberplate section
        let mut generators = payload_with_len(6 + 0xF4);
        put_u32(&mut generators, 0, 0);
        bytes.extend(block_bytes(12, generators));
        // 13, 14: empty
        bytes.extend(block_bytes(13, Vec::new()));
        bytes.extend(block_bytes(14, Vec::new()));
        // 15: player info
        let mut info = payload_with_len(0x2C);
        put_u32(&mut info, 0, 0x28);
        put_u32(&mut info, 4, 123_456);
        put_u32(&mut info, 0x10, 100_000);
        bytes.extend(block_bytes(15, info));
        // 16: stats
        let mut stats = payload_with_len(0x794);
        put_f32(&mut stats, 0, 1.5);
        put_u32(&mut stats, 0x148, 77);
        if let Some(slot) = stats.get_mut(0x544..0x549) {
            slot.copy_from_slice(b"MISS1");
        }
        put_u32(&mut stats, 0x584, 3);
        bytes.extend(block_bytes(16, stats));
        // 17: set pieces, fixed
        bytes.extend(block_bytes(17, payload_with_len(0x1A44)));
        // 18: models, fixed
        bytes.extend(block_bytes(18, payload_with_len(0x66CC)));
        // 19: ped relationships, fixed
        bytes.extend(block_bytes(19, payload_with_len(0x280)));
        // 20: tags
        let mut tags = payload_with_len(4 + SAMPLE_TAG_COUNT);
        put_u32(&mut tags, 0, u32::try_from(SAMPLE_TAG_COUNT).unwrap_or_default());
        if let Some(slot) = tags.get_mut(4..4 + SAMPLE_TAG_COUNT)
        {
            slot.copy_from_slice(&[255, 0, 240, 255, 136]);
        }
        bytes.extend(block_bytes(20, tags));
        // 21: IPL flags, fixed
        let mut ipl = payload_with_len(0x103);
        put_u32(&mut ipl, 0, 256);
        bytes.extend(block_bytes(21, ipl));
        // 22: shopping, one 4-byte flag section
        let mut shopping = payload_with_len(8 + 4);
        put_u32(&mut shopping, 0, 0);
        put_u32(&mut shopping, 4, 4);
        bytes.extend(block_bytes(22, shopping));
        // 23: gang wars
        let mut wars = payload_with_len(0x5C);
        put_u32(&mut wars, 0, 0x58);
        put_u32(&mut wars, 8, 2);
        put_u32(&mut wars, 0x24, 1);
        put_u32(&mut wars, 0x28, 2);
        bytes.extend(block_bytes(23, wars));
        // 24: two stunt jumps, first completed
        let mut jumps = payload_with_len(4 + 2 * 0x44);
        put_u32(&mut jumps, 0, 2);
        if let Some(slot) = jumps.get_mut(4 + 0x40) {
            *slot = 1;
        }
        bytes.extend(block_bytes(24, jumps));
        // 25: no ENEX connections
        let mut enex = payload_with_len(4);
        put_u32(&mut enex, 0, 0);
        bytes.extend(block_bytes(25, enex));
        // 26: radio data, fixed
        bytes.extend(block_bytes(26, payload_with_len(0xEFC)));
        // 27: markers, fixed
        bytes.extend(block_bytes(27, payload_with_len(0x8C)));
        // padding + checksum
        bytes.resize(layout::CHECKSUM_OFFSET, 0);
        let checksum = layout::additive_checksum(&bytes);
        bytes.extend_from_slice(&checksum.to_le_bytes());
        return bytes;
    }

    fn put_u16(payload: &mut [u8], offset: usize, value: u16)
    {
        let Some(slot) = payload.get_mut(offset..offset.saturating_add(2)) else {
            return;
        };
        slot.copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn parses_every_documented_block_and_checksum()
    {
        let bytes = sample_save();
        let save = SaSaveFile::parse(bytes).fixture("parse the fixture");
        assert_eq!(save.blocks.len(), layout::BLOCK_COUNT, "all documented blocks are located");
        assert!(save.checksum_ok(), "the fixture checksum verifies");
        let dump = SaSaveDump::read(&save);
        let header = dump.header.expect("header view");
        assert_eq!(header.version, SAMPLE_VERSION);
        assert_eq!(header.save_name, "Editor Fixture");
        assert_eq!(header.weather, 11);
        assert_eq!(header.max_wanted_level, 6);
        let script = dump.script.expect("script view");
        assert_eq!(script.mission_count, 7);
        assert_eq!(script.thread_count, 0);
        assert_eq!(dump.players.len(), 1);
        assert_eq!(dump.players.first().map(|player| player.model), Some(299));
        let info = dump.player_info.expect("player info");
        assert_eq!(info.money, 123_456);
        let stats = dump.stats.expect("stats");
        assert_eq!(stats.float_stats.first().copied(), Some(1.5));
        assert_eq!(stats.int_stats.first().copied(), Some(77));
        assert_eq!(stats.last_mission, "MISS1");
        let tags = dump.tags.expect("tags");
        assert_eq!(tags.count, SAMPLE_TAG_COUNT);
        assert_eq!(tags.alphas, vec![255, 0, 240, 255, 136]);
        assert_eq!(tags.fully_painted, 2);
        assert_eq!(tags.unpainted, 1);
        let wars = dump.gang_wars.expect("gang wars");
        assert_eq!(wars.stage, 2);
        let jumps = dump.stunt_jumps.expect("stunt jumps");
        assert_eq!(jumps.count, 2);
        assert_eq!(jumps.completed, vec![0]);
    }

    #[test]
    fn a_corrupt_checksum_is_reported_but_still_parsed()
    {
        let mut bytes = sample_save();
        if let Some(byte) = bytes.get_mut(0x100)
        {
            *byte = byte.wrapping_add(1);
        }
        let save = SaSaveFile::parse(bytes).fixture("parse the edited fixture");
        assert!(!save.checksum_ok());
        assert!(
            save.notes.iter().any(|note| note.contains("checksum")),
            "the notes explain the mismatch: {:?}",
            save.notes
        );
    }

    #[test]
    fn a_short_file_is_refused()
    {
        let error = SaSaveFile::parse(vec![0u8; 16]).expect_err("a short file is refused");
        assert!(error.to_string().contains("bytes"));
    }
}

#[cfg(test)]
mod edit_tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    use crate::prelude::unix_now;
    use crate::workspace::sa_save::address::resolve;
    use crate::workspace::sa_save::edit::edit_save;

    fn sample_file(name: &str) -> std::path::PathBuf
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-sa-save-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).fixture("create fixture dir");
        return root;
    }

    #[test]
    fn resolves_named_and_raw_addresses()
    {
        let fixture = super::tests::sample_save_for_editing();
        let save = SaSaveFile::parse(fixture).fixture("parse");
        let money = resolve(&save, "player_info.money").fixture("money address");
        assert_eq!(money.read(&save.bytes), Some("123456".to_string()));
        let tag = resolve(&save, "tags.4").fixture("tag address");
        assert_eq!(tag.read(&save.bytes), Some("136".to_string()));
        let stat = resolve(&save, "stats.float.0").fixture("float stat");
        assert_eq!(stat.read(&save.bytes), Some("1.5".to_string()));
        let raw = resolve(&save, "block.16.u32.0x148").fixture("raw stat");
        assert_eq!(raw.read(&save.bytes), Some("77".to_string()));
        assert!(resolve(&save, "tags.5").is_err(), "an out-of-range tag is refused");
        assert!(resolve(&save, "player.3.health").is_err(), "a missing player is refused");
        assert!(resolve(&save, "nonsense.field").is_err());
    }

    #[test]
    fn applies_edits_refreshes_checksum_and_round_trips()
    {
        let fixture = super::tests::sample_save_for_editing();
        let mut save = SaSaveFile::parse(fixture).fixture("parse");
        let changes = super::edit::apply_edits(
            &mut save,
            &[
                ("player_info.money".to_string(), "999".to_string()),
                ("tags.1".to_string(), "255".to_string()),
                ("stats.int.0".to_string(), "123".to_string()),
                ("player.0.health".to_string(), "250".to_string()),
                ("gang_wars.enabled".to_string(), "true".to_string()),
                ("header.name".to_string(), "Edited Save".to_string()),
            ],
        )
        .fixture("apply edits");
        assert_eq!(changes.len(), 6);
        assert!(save.checksum_ok(), "the checksum is refreshed");
        assert_eq!(resolve(&save, "player_info.money").ok().and_then(|f| f.read(&save.bytes)), Some("999".to_string()));
        assert_eq!(resolve(&save, "tags.1").ok().and_then(|f| f.read(&save.bytes)), Some("255".to_string()));
        assert_eq!(resolve(&save, "header.name").ok().and_then(|f| f.read(&save.bytes)), Some("Edited Save".to_string()));
        let reparsed = SaSaveFile::parse(save.bytes.clone()).fixture("reparse");
        assert!(reparsed.checksum_ok());
        assert!(super::edit::apply_edits(
            &mut save,
            &[("player_info.money".to_string(), "not-a-number".to_string())],
        )
        .is_err());
    }

    #[test]
    fn in_place_edit_saves_a_verified_backup_and_output_edit_leaves_source()
    {
        let root = sample_file("edit");
        let path = root.join("GTASAsf1.b");
        let original = super::tests::sample_save_for_editing();
        std::fs::write(&path, &original).fixture("write fixture save");
        let backup_dir = root.join("backups");
        let report = edit_save(
            &path,
            None,
            Some(&backup_dir),
            &[("player_info.money".to_string(), "5000".to_string())],
        )
        .fixture("in-place edit");
        let backup = report.backup.clone().fixture("backup path");
        assert_eq!(std::fs::read(&backup).fixture("read backup"), original, "the backup is the original bytes");
        let written = SaSaveFile::parse(std::fs::read(&path).fixture("read edited")).fixture("parse edited");
        assert!(written.checksum_ok());
        assert_eq!(resolve(&written, "player_info.money").ok().and_then(|f| f.read(&written.bytes)), Some("5000".to_string()));
        let output = root.join("derived.b");
        let derived = edit_save(
            &path,
            Some(&output),
            None,
            &[("tags.0".to_string(), "0".to_string())],
        )
        .fixture("derived edit");
        assert!(derived.backup.is_none(), "a derived edit makes no backup");
        let source = SaSaveFile::parse(std::fs::read(&path).fixture("read source")).fixture("parse source");
        assert_eq!(resolve(&source, "tags.0").ok().and_then(|f| f.read(&source.bytes)), Some("255".to_string()), "the source is untouched by a derived edit");
        let derived_save = SaSaveFile::parse(std::fs::read(&output).fixture("read derived")).fixture("parse derived");
        assert_eq!(resolve(&derived_save, "tags.0").ok().and_then(|f| f.read(&derived_save.bytes)), Some("0".to_string()));
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod reproduce_tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    use crate::prelude::unix_now;
    use crate::workspace::sa_save::copy::copy_state;
    use crate::workspace::sa_save::edit::{apply_edits, refresh_checksum};
    use crate::workspace::sa_save::layout::{CHECKSUM_OFFSET, MARKER, SaSaveFile};
    use crate::workspace::sa_save::presets::preset_edits;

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
        let base = super::tests::sample_save_for_editing();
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
    fn presets_expand_to_explicit_writes_and_apply()
    {
        let fixture = super::tests::sample_save_for_editing();
        let save = SaSaveFile::parse(fixture).fixture("parse");
        let tags = preset_edits(&save, "tags-complete").fixture("tags preset");
        assert_eq!(tags.len(), 5, "one write per tag");
        assert!(tags.iter().all(|(address, value)| address.starts_with("tags.") && value == "255"));
        let loadout = preset_edits(&save, "weapons-loadout").fixture("loadout preset");
        assert_eq!(loadout.len(), 26, "two writes per weapon slot");
        let jumps = preset_edits(&save, "stunt-jumps-complete").fixture("jumps preset");
        assert_eq!(jumps.len(), 4, "completed and found for both jumps");
        assert!(preset_edits(&save, "no-such-preset").is_err());
        let mut edited = SaSaveFile::parse(sample_for_presets()).fixture("parse editable");
        let clear = preset_edits(&edited, "tags-clear").fixture("clear");
        apply_edits(&mut edited, &clear).fixture("apply clear");
        let rich = preset_edits(&edited, "money-rich").fixture("rich");
        apply_edits(&mut edited, &rich).fixture("apply rich");
        let wanted = preset_edits(&edited, "wanted-clear").fixture("wanted");
        apply_edits(&mut edited, &wanted).fixture("apply wanted");
        assert!(edited.checksum_ok());
        assert_eq!(resolve(&edited, "tags.0").ok().and_then(|f| f.read(&edited.bytes)), Some("0".to_string()));
        assert_eq!(resolve(&edited, "player_info.money").ok().and_then(|f| f.read(&edited.bytes)), Some("999999999".to_string()));
        assert_eq!(resolve(&edited, "player.0.wanted_level").ok().and_then(|f| f.read(&edited.bytes)), Some("0".to_string()));
    }

    fn sample_for_presets() -> Vec<u8>
    {
        return super::tests::sample_save_for_editing();
    }

    #[test]
    fn copy_state_copies_a_block_and_named_prefix_into_a_new_file()
    {
        let root = sample_file("copy");
        let source = root.join("source.b");
        let target = root.join("target.b");
        let output = root.join("output.b");
        let fixture = super::tests::sample_save_for_editing();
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
        std::fs::write(&source, super::tests::sample_save_for_editing()).fixture("write source");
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
        let fixture = super::tests::sample_save_for_editing();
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
        let fixture = super::tests::sample_save_for_editing();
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
        let fixture = super::tests::sample_save_for_editing();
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
            ("garage.0.car.0.model", "411"),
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
        expect("stored_car.0.model", "411");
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
}
