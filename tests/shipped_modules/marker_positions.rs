//! Marker positions read by each package's shipped WebAssembly module. The fixtures use the
//! games' real file framing with made-up places.

use crate::install::{Install, pack_vpp, shipped_codec};
use sa_mod_manager_plugin_host::MarkerPosition;

fn positions(install: &Install, codec_id: &str) -> Result<Vec<MarkerPosition>, String>
{
    return shipped_codec(codec_id).of(install).marker_positions()
    .map_err(|err| return err.to_string())
    .map(|positions| return positions.expect("a position codec answers or refuses"));
}

fn identity(install: &Install, codec_id: &str) -> String
{
    return shipped_codec(codec_id).of(install).source_identity(None, None)
    .expect("identity runs")
    .expect("identity present");
}

/// Places by their two numbers on the map and their height.
fn unnamed(places: &[[f64; 3]]) -> Vec<MarkerPosition>
{
    return places
        .iter()
        .map(|[x, y, height]| return MarkerPosition { world: [*x, *y], height: Some(*height), ..MarkerPosition::default() })
        .collect();
}

/// A `CREATE_SNAPSHOT_PICKUP` call as the game's script holds it.
fn snapshot_call(x: f32, y: f32) -> Vec<u8>
{
    let mut call = 0x0958u16.to_le_bytes().to_vec();
    for value in [x, y, 12.0]
    {
        call.push(6);
        call.extend_from_slice(&value.to_le_bytes());
    }
    call.extend_from_slice(&[2, 0xd0, 0x2d]);
    return call;
}

#[test]
fn gta_sa_positions_come_from_the_script_and_the_level_files()
{
    let install = Install::new("sa-positions");
    let script = [vec![0; 7], snapshot_call(1.5, -2.5), vec![0; 3], snapshot_call(-8.0, 4.0)];
    install.write("data/script/main.scm", &script.concat());
    assert_eq!(
        positions(&install, "gta-sa.snapshot-positions"),
        Ok(unnamed(&[[1.5, -2.5, 12.0], [-8.0, 4.0, 12.0]]))
    );
    let error = positions(&install, "gta-sa.oyster-positions").expect_err("no oysters");
    assert!(error.contains("creates no oysters"), "{error}");
    let error = positions(&install, "gta-sa.tag-positions").expect_err("no level file");
    assert!(error.contains("`data/gta.dat`"), "{error}");
    let error = positions(&install, "gta-sa.seventh-positions").expect_err("unknown");
    assert!(error.contains("names no collectible"), "{error}");

    install.write("data/gta.dat", b"IDE DATA\\MAPS\\tags.ide\r\nIPL DATA\\MAPS\\city.ipl\r\n");
    install.write("data/maps/tags.ide", b"objs\r\n1524, tag_front, tags, 60, 1048576\r\nend\r\n");
    install.write(
        "data/maps/city.ipl",
        b"inst\r\n1524, tag_front, 0, 2046.4, -1635.8, 13.5, 0, 0, 0, 1, -1\r\nend\r\n",
    );
    assert_eq!(
        positions(&install, "gta-sa.tag-positions"),
        Ok(unnamed(&[[2046.4, -1635.8, 13.5]]))
    );
    let error = positions(&install, "gta-sa.door-positions").expect_err("no doors yet");
    assert!(error.contains("has a door"), "{error}");
    let script_only = identity(&install, "gta-sa.snapshot-positions");
    let before = identity(&install, "gta-sa.tag-positions");
    install.write("data/maps/city.ipl", b"inst\r\nend\r\n");
    assert_ne!(identity(&install, "gta-sa.tag-positions"), before, "a map file changed");
    assert_eq!(identity(&install, "gta-sa.snapshot-positions"), script_only);
    install.write(
        "data/maps/city.ipl",
        b"enex\r\n5.5, -6.5, 1, 0, 1, 1, 8, 5, -7, 1, 0, 0, 4, \"HOME\", 0, 2, 0, 24\r\n\
          7, 8, 1000, 0, 1, 1, 8, 7, 9, 1000, 0, 3, 4, \"HOME\", 0, 2, 0, 24\r\nend\r\n",
    );
    assert_eq!(
        positions(&install, "gta-sa.door-positions"),
        Ok(unnamed(&[[5.5, -6.5, 1.0], [7.0, 8.0, 1000.0]])),
        "a save numbers the doors in this order"
    );
}

/// A door and a weapon as the game's files hold them, in the map files and in the script.
#[test]
fn gta_sa_doors_and_pickups_have_a_name_and_a_note()
{
    let install = Install::new("sa-places");
    install.write("data/gta.dat", b"IPL DATA\\MAPS\\city.ipl\r\n");
    install.write(
        "data/maps/city.ipl",
        b"enex\r\n5.5, -6.5, 1, 0, 1, 1, 8, 5, -7, 1, 0, 0, 0, \"\", 0, 2, 0, 24\r\n\
          7, 8, 1, 0, 1, 1, 8, 7, 9, 301, 0, 0, 0, \"\", 0, 2, 0, 24\r\nend\r\n",
    );
    // A text file without a text.
    let texts = [[4, 0, 8, 0].as_slice(), b"TABL", &[12, 0, 0, 0], b"MAIN\0\0\0\0", &[24, 0, 0, 0], b"TKEY", &[0; 4], b"TDAT", &[0; 4]].concat();
    install.write("text/american.gxt", &texts);
    let mut script = vec![0xA4, 0x03, 9];
    script.extend_from_slice(b"INITIAL\0");
    script.extend_from_slice(&[0x2B, 0x03, 5, 0x63, 0x01, 4, 15, 4, 60]);
    for value in [1.5_f32, -2.5, 12.0]
    {
        script.push(6);
        script.extend_from_slice(&value.to_le_bytes());
    }
    script.extend_from_slice(&[2, 0xd0, 0x2d]);
    install.write("data/script/main.scm", &script);
    let told = |id: &str, name: Option<&str>, note: &str, [x, y, height]: [f64; 3]| {
        return MarkerPosition { id: Some(id.to_string()), world: [x, y], height: Some(height), name: name.map(str::to_string), note: Some(note.to_string()), ..MarkerPosition::default() };
    };
    assert_eq!(positions(&install, "gta-sa.pickup-positions"), Ok(vec![told("weapon", Some("AK-47"), "60 rounds", [1.5, -2.5, 12.0])]));
    let lift = MarkerPosition { end: Some([7.0, 9.0]), ..told("passage", Some("Way up"), "Comes out 300 m further up", [7.0, 8.0, 1.0]) };
    let door = MarkerPosition { id: Some("building".to_string()), world: [5.5, -6.5], height: Some(1.0), ..MarkerPosition::default() };
    assert_eq!(positions(&install, "gta-sa.entrance-positions"), Ok(vec![door, lift]));
    let error = positions(&install, "gta-sa.activity-positions").expect_err("no archive").to_string();
    assert!(error.contains("`models/gta3.img`"), "{error}");
}

#[test]
fn saints_row_2_positions_carry_the_checklist_ids()
{
    let install = Install::new("sr2-positions");
    let tags = b"$Tagging Spot:\t\"tagging_spots_spot01\"\r\n$Pos:\t<4.0 9.0 -6.0>\r\n\r\n\
$Tagging Spot:\t\"tagging_spots_spot00\"\r\n$Pos:\t<1.0 9.0 2.0>\r\n";
    let jumps = b"$Navpoint:\t\"stunt_jumps_$t001\"\r\n$Type:\t\"ground\"\r\n$Pos:\t<7.0 9.0 8.0>\r\n";
    install.write(
        "common.vpp_pc",
        &pack_vpp(&[
            ("tagging_spots.cts", tags),
            ("stunt_jumps.cts", jumps),
            ("exploration.cts", b"#Navpoints\r\n"),
        ]),
    );
    let at = |id: &str, world, height| return MarkerPosition { id: Some(id.to_string()), world, height, ..MarkerPosition::default() };
    assert_eq!(
        positions(&install, "saints-row-2.tag-positions"),
        Ok(vec![at("tagging_spots_spot00", [1.0, 2.0], Some(9.0)), at("tagging_spots_spot01", [4.0, -6.0], Some(9.0))])
    );
    assert_eq!(
        positions(&install, "saints-row-2.stunt-jump-positions"),
        Ok(vec![at("stunt_jumps_$t001", [7.0, 8.0], None)]),
        "a jump is in the air"
    );
    for (codec_id, reason) in [
        ("saints-row-2.secret-area-positions", "found no place in `exploration.cts`"),
        ("saints-row-2.barnstorming-positions", "`barnstorming.cts` is not in Mods"),
        ("saints-row-2.seventh-positions", "saints-row-2.race-positions"),
    ]
    {
        let error = positions(&install, codec_id).expect_err("refused");
        assert!(error.contains(reason), "{codec_id}: {error}");
    }
}

/// Things to do start where a table says, and a territory is marked in its middle.
#[test]
fn saints_row_2_places_what_the_tables_and_the_city_file_say()
{
    let install = Install::new("sr2-starts");
    let table = b"<root><Table><Racing><Name>bike</Name><Start_Location>Start_B</Start_Location></Racing></Table></root>";
    let points = b"$Navpoint:\t\"start_a\"\r\n$Pos:\t<1.0 9.0 2.0>\r\n\r\n$Navpoint:\t\"start_b\"\r\n$Pos:\t<3.0 9.0 4.0>\r\n";
    let hoods = b"<root><Table><Neighborhood><Name>Docks</Name></Neighborhood></Table></root>";
    let mut city = b"city".to_vec();
    city.extend(6u32.to_le_bytes());
    city.extend(b"Docks\0\0\0");
    city.extend(4u32.to_le_bytes());
    for corner in [[0.0f32, 5.0, 0.0], [10.0, 5.0, 0.0], [10.0, 5.0, 20.0], [0.0, 5.0, 20.0]]
    {
        city.extend(corner.into_iter().flat_map(f32::to_le_bytes));
    }
    install.write(
        "common.vpp_pc",
        &pack_vpp(&[
            ("racing_sr2_city.xtbl", table),
            ("diversion_start_sr2_city.cts", points),
            ("neighborhoods.xtbl", hoods),
            ("sr2_city.city_pc", &city),
        ]),
    );
    let at = |id: &str, world, height| return MarkerPosition { id: Some(id.to_string()), world, height, ..MarkerPosition::default() };
    assert_eq!(
        positions(&install, "saints-row-2.race-positions"),
        Ok(vec![at("bike", [3.0, 4.0], Some(9.0)), at("gold-bike", [3.0, 4.0], Some(9.0))])
    );
    assert_eq!(positions(&install, "saints-row-2.territory-positions"), Ok(vec![at("Docks", [5.0, 10.0], None)]));
    let error = positions(&install, "saints-row-2.crib-positions").expect_err("no cribs");
    assert!(error.contains("cribs"), "{error}");
}

#[test]
fn gta_iv_and_gta_v_say_what_the_install_lacks()
{
    let install = Install::new("rage-refusals");
    let error = positions(&install, "gta-iv.pigeon-positions").expect_err("no game");
    assert!(error.contains("GTAIV.exe"), "{error}");
    let error = positions(&install, "gta-iv.seventh-positions").expect_err("unknown");
    assert!(error.contains("gta-iv.stunt-jump-positions"), "{error}");
    for (codec_id, reason) in [
        ("gta-iv.pause-map", "no map textures"),
        ("gta-v.map-tiles", "no `x64b.rpf`"),
        ("gta-v.seventh", "no codec `gta-v.seventh`"),
    ]
    {
        let error = shipped_codec(codec_id).of(&install).map_image(None, None)
        .expect_err("refused")
        .to_string();
        assert!(error.contains(reason), "{codec_id}: {error}");
    }
}

#[test]
fn city_places_are_read_from_a_loose_file_and_from_an_archive()
{
    let at = |id: &str, world, height| return MarkerPosition { id: Some(id.to_string()), world, height: Some(height), ..MarkerPosition::default() };
    let loose = Install::new("sr2-city-loose");
    loose.write(
        "Mods/cds_sr2_city.cts",
        b"$Navpoint: cds_sr2_city_a\n$Pos: <1.5 2.5 3.5>\n\
$Navpoint: cds_sr2_city_a\n$Pos: <9 9 9>\n\
$Navpoint: \"other\"\n$Pos: <4 5 6>\n",
    );
    assert_eq!(positions(&loose, "saints-row-2.cds-positions"), Ok(vec![at("cds_sr2_city_a", [1.5, 3.5], 2.5)]));
    assert_eq!(
        identity(&loose, "saints-row-2.cds-positions"),
        "sha256:6695be4b4e838b4f515a8c8fe8c5ee5f83694e30b46d3a34b1c1c2858e7befde"
    );
    let names = shipped_codec("saints-row-2.cts-navpoints").of(&loose).item_names("cds_sr2_city.cts", "cds_sr2_city_");
    let item = "cds_sr2_city_a".to_string();
    assert_eq!(names.expect("the module runs"), Some(vec![(item.clone(), item)]));

    let archived = Install::new("sr2-city-archived");
    let content = b"$Navpoint: cds_sr2_city_vpp\n$Pos: <7 8 9>\n";
    archived.write("city.vpp_pc", &pack_vpp(&[("cds_sr2_city.cts", content)]));
    assert_eq!(positions(&archived, "saints-row-2.cds-positions"), Ok(vec![at("cds_sr2_city_vpp", [7.0, 9.0], 8.0)]));
}
