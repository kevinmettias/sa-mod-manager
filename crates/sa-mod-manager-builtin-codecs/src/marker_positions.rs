//! Marker positions read by the shipped WebAssembly module. The fixtures use the
//! games' real file framing with made-up places.

use super::map_images::{Install, shipped_codec};
use super::tests::pack_vpp;
use sa_mod_manager_plugin_host::MarkerPosition;

fn positions(install: &Install, codec_id: &str) -> Result<Vec<MarkerPosition>, String>
{
    return sa_mod_manager_plugin_host::marker_positions(
        &shipped_codec(codec_id, "gta-sa.positions.wasm"),
        install.root(),
    )
    .map_err(|err| return err.to_string())
    .map(|positions| return positions.expect("a position codec answers or refuses"));
}

fn identity(install: &Install, codec_id: &str) -> String
{
    return sa_mod_manager_plugin_host::source_identity(
        &shipped_codec(codec_id, "gta-sa.positions.wasm"),
        install.root(),
        None,
        None,
    )
    .expect("identity runs")
    .expect("identity present");
}

fn unnamed(worlds: &[[f64; 2]]) -> Vec<MarkerPosition>
{
    return worlds
        .iter()
        .map(|world| return MarkerPosition { id: None, world: *world })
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
    std::fs::create_dir_all(install.root().join("data/script")).expect("create script folder");
    std::fs::create_dir_all(install.root().join("data/maps")).expect("create map folder");
    let script = [vec![0; 7], snapshot_call(1.5, -2.5), vec![0; 3], snapshot_call(-8.0, 4.0)];
    install.write("data/script/main.scm", &script.concat());
    assert_eq!(
        positions(&install, "gta-sa.snapshot-positions"),
        Ok(unnamed(&[[1.5, -2.5], [-8.0, 4.0]]))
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
        Ok(unnamed(&[[2046.4, -1635.8]]))
    );
    let script_only = identity(&install, "gta-sa.snapshot-positions");
    let before = identity(&install, "gta-sa.tag-positions");
    install.write("data/maps/city.ipl", b"inst\r\nend\r\n");
    assert_ne!(identity(&install, "gta-sa.tag-positions"), before, "a map file changed");
    assert_eq!(identity(&install, "gta-sa.snapshot-positions"), script_only);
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
    let at = |id: &str, world| return MarkerPosition { id: Some(id.to_string()), world };
    assert_eq!(
        positions(&install, "saints-row-2.tag-positions"),
        Ok(vec![at("tagging_spots_spot00", [1.0, 2.0]), at("tagging_spots_spot01", [4.0, -6.0])])
    );
    assert_eq!(
        positions(&install, "saints-row-2.stunt-jump-positions"),
        Ok(vec![at("stunt_jumps_$t001", [7.0, 8.0])])
    );
    for (codec_id, reason) in [
        ("saints-row-2.secret-area-positions", "`exploration.cts` has no `$Navpoint` entry"),
        ("saints-row-2.barnstorming-positions", "`barnstorming.cts` is not in Mods"),
        ("saints-row-2.seventh-positions", "names no collectible"),
    ]
    {
        let error = positions(&install, codec_id).expect_err("refused");
        assert!(error.contains(reason), "{codec_id}: {error}");
    }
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
        let error = sa_mod_manager_plugin_host::map_image(
            &shipped_codec(codec_id, "gta-v.save.wasm"),
            install.root(),
            None,
            None,
        )
        .expect_err("refused")
        .to_string();
        assert!(error.contains(reason), "{codec_id}: {error}");
    }
}
