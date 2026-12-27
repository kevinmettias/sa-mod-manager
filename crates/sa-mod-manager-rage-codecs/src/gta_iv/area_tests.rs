//! Neighbourhoods from made-up zone and text files in the game's framing.

use super::areas::{area_sources, areas};
use super::game_text::label_hash;
use crate::test_files::MemoryFiles;

const ZONES: &str = "common/data/info.zon";
const TEXTS: &str = "common/text/american.gxt";

fn block(tag: &[u8; 4], contents: &[u8]) -> Vec<u8>
{
    let size = u32::try_from(contents.len()).expect("a small block");
    return [tag.as_slice(), &size.to_le_bytes(), contents].concat();
}

/// A text table without its name: the keys, sorted by hash as the game has
/// them, and the texts.
fn table(texts: &[(&str, &str)]) -> Vec<u8>
{
    let mut data = Vec::new();
    let mut keys: Vec<(u32, u32)> = Vec::new();
    for (label, text) in texts
    {
        keys.push((label_hash(label), u32::try_from(data.len()).expect("small")));
        data.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    }
    keys.sort_unstable();
    let keys: Vec<u8> = keys
        .iter()
        .flat_map(|(hash, place)| return [place.to_le_bytes(), hash.to_le_bytes()].concat())
        .collect();
    return [block(b"TKEY", &keys), block(b"TDAT", &data)].concat();
}

/// A text file whose table `MAIN` has these texts, and which has a table of
/// a mission beside it.
fn text_file(texts: &[(&str, &str)]) -> Vec<u8>
{
    let main = table(texts);
    let first = 4 + 8 + 2 * 12;
    let mission = u32::try_from(first + main.len()).expect("small");
    let entries = [
        b"MAIN\0\0\0\0".as_slice(),
        &u32::try_from(first).expect("small").to_le_bytes(),
        b"MISSION1",
        &mission.to_le_bytes(),
    ]
    .concat();
    let header = [4_u16.to_le_bytes(), 16_u16.to_le_bytes()].concat();
    let other = [b"MISSION1".to_vec(), table(&[("HARB", "Another harbour")])].concat();
    return [header, block(b"TABL", &entries), main, other].concat();
}

fn install(zones: &str, texts: Vec<u8>) -> MemoryFiles
{
    return MemoryFiles::default().with(ZONES, zones.as_bytes().to_vec()).with(TEXTS, texts);
}

#[test]
fn a_zone_is_a_box_with_the_name_the_game_shows()
{
    let files = install(
        "zone\r\n\
         HARB1, 0, 10.5, 20.0, -20.0, 40.0, 60.0, 350.0, 1, HARB\r\n\
         HARB2, 0, 40.0, 20.0, 350.0, 50.0, 30.0, 12.5, 1, harb\r\n\
         TUNN1, 0, 0.0, 0.0, -50.0, 90.0, 90.0, -20.0, 1, TUNN\r\n\
         NEW1, 0, 0.0, 0.0, -20.0, 90.0, 90.0, 20.0, 1, NONAME\r\n\
         end\r\n",
        text_file(&[("HARB", "The Harbour"), ("TUNN", "A Tunnel")]),
    );
    let found = areas(&files).expect("areas");
    assert_eq!(found.len(), 2, "the tunnel is under the river and a zone has no name");
    assert!(found.iter().all(|area| return area.name == "The Harbour"));
    assert_eq!(
        found.first().expect("one").outline,
        [[10.5, 20.0], [40.0, 20.0], [40.0, 60.0], [10.5, 60.0]]
    );
}

#[test]
fn the_boroughs_come_after_the_neighbourhoods_and_are_told_apart_by_their_level()
{
    let zones = "HARB1, 0, 0.0, 0.0, -20.0, 9.0, 9.0, 350.0, 1, HARB\r\n\
                 HOVE1, 0, 56.0, 0.0, -20.0, 60.0, 9.0, 350.0, 1, HOBEH\r\n\
                 BRID1, 0, 40.0, 0.0, -20.0, 60.0, 2.0, 350.0, 1, BRBRO\r\n";
    let texts = text_file(&[("HARB", "The Harbour"), ("HOBEH", "Hove Beach"), ("BRBRO", "Broker Bridge")]);
    let files = install(zones, texts).with(
        "common/data/map.zon",
        b"mzon\r\n\
          ONE, 0, 0.0, 0.0, -40.0, 50.0, 60.0, 460.0, 2, NOTEXT\r\n\
          TWO, 0, 50.0, 0.0, -40.0, 55.0, 60.0, 460.0, 2, NOTEXT\r\n\
          BRKLYN1, 0, 55.0, 60.0, -40.0, 90.0, 99.0, 460.0, 0, NOTEXT\r\n\
          BRKLYN5, 0, 55.0, 0.0, -40.0, 90.0, 60.0, 460.0, 0, NOTEXT\r\n\
          FOUR, 0, 90.0, 0.0, -40.0, 95.0, 60.0, 460.0, 9, NOTEXT\r\n\
          end\r\n"
            .to_vec(),
    );
    let found = areas(&files).expect("areas");
    let names: Vec<(&str, Option<&str>)> = found.iter().map(|area| return (area.name.as_str(), area.region)).collect();
    let expected = [
        ("The Harbour", Some("Algonquin")),
        ("Hove Beach", Some("Broker")),
        ("Broker Bridge", None),
        ("Algonquin", None),
        ("Algonquin", None),
        ("Dukes", None),
        ("Broker", None),
    ];
    assert_eq!(names, expected, "no borough has the last level");
    assert_eq!(found.last().expect("one").outline, [[55.0, 0.0], [90.0, 0.0], [90.0, 60.0], [55.0, 60.0]]);
    assert_eq!(area_sources(&files).expect("the files").len(), 3);
}

#[test]
fn files_without_areas_are_refused_with_the_reason()
{
    let zone = "HARB1, 0, 0.0, 0.0, -20.0, 9.0, 9.0, 350.0, 1, HARB\r\n";
    let texts = text_file(&[("OTHER", "Elsewhere")]);
    let old = [2_u16.to_le_bytes(), 16_u16.to_le_bytes()].concat();
    let cut = texts.get(..40).expect("longer").to_vec();
    for (files, reason) in [
        (MemoryFiles::default(), "`common/data/info.zon` is missing"),
        (MemoryFiles::default().with(ZONES, Vec::new()), "`common/text/american.gxt` is missing"),
        (install(zone, texts.clone()), "lists no zone"),
        (install("zone\r\nend\r\n", texts), "lists no zone"),
        (install(zone, old), "version 4"),
        (install(zone, cut), "read past the end"),
    ]
    {
        let error = areas(&files).expect_err(reason).to_string();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn a_file_of_the_update_folder_replaces_the_one_of_the_game()
{
    let zone = "HARB1, 0, 0.0, 0.0, -20.0, 9.0, 9.0, 350.0, 1, HARB\r\n";
    let files = install(zone, text_file(&[("HARB", "Harbour")]))
        .with("update/common/text/american.gxt", text_file(&[("HARB", "New Harbour")]));
    assert_eq!(
        area_sources(&files),
        Ok(vec![ZONES.to_string(), "update/common/text/american.gxt".to_string()])
    );
    assert_eq!(areas(&files).expect("areas").first().expect("one").name, "New Harbour");
}

#[test]
fn a_label_has_the_hash_the_game_computes()
{
    // The model of the pigeons, which the scripts name by its hash.
    assert_eq!(label_hash("CJ_Pigeon_1"), 0x9895_2AEB);
}
