use super::*;
use crate::prelude::FixtureValue;

const SAMPLE_VERSION: u32 = 0x35DA_1E75;
const SAMPLE_TAG_COUNT: usize = 5;

fn sample_save() -> Vec<u8>
{
    return super::fixture::sample_save_for_editing();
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
