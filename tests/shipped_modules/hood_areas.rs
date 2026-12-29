//! The hoods of Saints Row 2 as areas of the map, read by the package's shipped
//! WebAssembly module. The fixture uses the game's real file framing with
//! made-up hoods.

use crate::install::{Install, pack_vpp, shipped_codec};
use sa_mod_manager_plugin_host::NamedArea;

const AREAS: &str = "saints-row-2.areas";
const HOODS: &[u8] = b"<root><Table>\
<Neighborhood><Name>docks</Name><DisplayName>HOOD_DOCKS</DisplayName></Neighborhood>\
<Neighborhood><Name>caves</Name><District>Port</District><DisplayName>HOOD_CAVES</DisplayName></Neighborhood></Table></root>";
/// The one district goes by the same text as the docks.
const DISTRICTS: &[u8] = b"<root><Table><District><Name>Port</Name><DisplayName>HOOD_DOCKS</DisplayName></District></Table></root>";
/// The one race of the fixture starts in the caves.
const RACES: &[u8] = b"<root><Table><Racing><Name>bike</Name><Start_Location>start</Start_Location></Racing></Table></root>";
const RACE_START: &[u8] = b"$Navpoint:\t\"start\"\r\n$Pos:\t<4.0 -90.0 6.0>\r\n";
/// Files the module reads as well, with nothing in them here.
const PLACEMENT_FILES: [&str; 11] = [
    "cds_sr2_city.cts",
    "tagging_spots.cts",
    "stunt_jumps.cts",
    "exploration.cts",
    "barnstorming.cts",
    "mission_start_sr2_city.cts",
    "sr2_city.cts",
    "activity_start_sr2_city.cts",
    "hitman_sr2_city.cts",
    "cribs_sr2_city.cts",
    "shops_sr2_city.cts",
];
const TABLES: [&str; 5] = [
    "sr2_city_missions.xtbl",
    "hitman_sr2_city.xtbl",
    "sr2_city_chop_diversion.xtbl",
    "cribs.xtbl",
    "shops_sr2_city.xtbl",
];

fn le_word(number: usize) -> [u8; 4]
{
    return u32::try_from(number).expect("a small file").to_le_bytes();
}

/// A border as the city file has it: the name with its length, the number of
/// corners, and x, floor and z of each.
fn border(name: &str, floor: f32, reach: f32) -> Vec<u8>
{
    let mut record = le_word(name.len().saturating_add(1)).to_vec();
    record.extend(name.as_bytes());
    record.push(0);
    record.resize(record.len().next_multiple_of(4), 0);
    record.extend(4u32.to_le_bytes());
    for [x, z] in [[0.0, 0.0], [reach, 0.0], [reach, reach], [0.0, reach]]
    {
        record.extend([x, floor, z].into_iter().flat_map(f32::to_le_bytes));
    }
    return record;
}

/// A text table with one bucket: its header, the bucket, the place of each text,
/// then the hash of each id with the text in big-endian UTF-16.
fn texts() -> Vec<u8>
{
    // The CRC-32 of the ids in lower case, as the game stores them.
    let texts = [(0xC063_BB79_u32, "Harbour Side"), (0x16F2_5C4F, "Old Caves")];
    const HEADER: usize = 20;
    let list = texts.len().saturating_mul(4);
    let mut table = 0xA84C_7F73u32.to_le_bytes().to_vec();
    table.extend([1u16, 1].into_iter().flat_map(u16::to_le_bytes));
    table.extend([texts.len(), texts.len(), HEADER].into_iter().flat_map(le_word));
    let mut strings = Vec::new();
    for (hash, text) in texts
    {
        table.extend(le_word(HEADER.saturating_add(list).saturating_add(strings.len())));
        strings.extend(hash.to_be_bytes());
        strings.extend(text.encode_utf16().chain([0]).flat_map(u16::to_be_bytes));
    }
    table.extend(strings);
    return table;
}

/// The docks at the height of the streets, with the caves under a part of them.
fn install(name: &str, texts: &[u8]) -> Install
{
    let install = Install::new(name);
    let mut city = border("docks", -20.0, 10.0);
    city.extend(border("caves", -100.0, 8.0));
    let mut files =
        vec![("neighborhoods.xtbl", HOODS), ("districts.xtbl", DISTRICTS), ("sr2_city.city_pc", city.as_slice()), ("static_us.le_strings", texts)];
    files.extend([("racing_sr2_city.xtbl", RACES), ("diversion_start_sr2_city.cts", RACE_START)]);
    files.extend(PLACEMENT_FILES.map(|file| return (file, b"#Navpoints\r\n".as_slice())));
    files.extend(TABLES.map(|file| return (file, b"<root><Table></Table></root>".as_slice())));
    install.write("common.vpp_pc", &pack_vpp(&files));
    return install;
}

fn areas(install: &Install) -> Result<Option<Vec<NamedArea>>, String>
{
    return shipped_codec(AREAS).of(&install).areas().map_err(|err| return err.to_string());
}

#[test]
fn saints_row_2_hoods_carry_the_names_the_game_shows()
{
    let square = |name: &str, region: Option<&str>, [from_x, from_z]: [f64; 2], [to_x, to_z]: [f64; 2]| {
        let outline = vec![[from_x, from_z], [to_x, from_z], [to_x, to_z], [from_x, to_z]];
        return NamedArea { name: name.to_string(), region: region.map(str::to_string), outline };
    };
    let expected = [
        square("Harbour Side", None, [0.0, 0.0], [10.0, 10.0]),
        // The caves have the same places on the map, so only what is in them says
        // so: the start of the race, and the middle of the territory.
        square("Old Caves", Some("Harbour Side"), [3.0, 5.0], [5.0, 7.0]),
        square("Old Caves", Some("Harbour Side"), [3.0, 3.0], [5.0, 5.0]),
    ];
    // The race counts twice, for any medal and for gold.
    let install = install("sr2-areas", &texts());
    let found = || {
        let mut found = areas(&install).expect("the module answers").expect("with areas");
        found.dedup();
        return found;
    };
    assert_eq!(found(), expected, "a game without the file of the pickups has its hoods");

    // One that lies in the caves is in them as well.
    install.write("Mods/ultor_base.cts", b"$Navpoint:\t\"ultor_base_$i000\"\r\n$Pos:\t<7.0 -90.0 7.0>\r\n");
    let beside_it = square("Old Caves", Some("Harbour Side"), [6.0, 6.0], [8.0, 8.0]);
    assert!(found().contains(&beside_it), "{:?}", found());
}

#[test]
fn saints_row_2_without_the_games_texts_names_no_hood()
{
    let error = areas(&install("sr2-areas-no-texts", b"no texts")).expect_err("refused");
    assert!(error.contains("no hood of `neighborhoods.xtbl`"), "{error}");
}
