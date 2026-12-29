//! The Saints Row 2 codecs, as the package's module runs them.

use crate::adapter_codecs::CodecSet;
use crate::parse_save_layout;
use crate::progress::{
    ManualMarks, evaluate_progress, parse_progress_with_codecs,
};
use crate::world_map::MarkerPosition;
use crate::prelude::*;

fn temp_root(name: &str) -> PathBuf
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-sr2-codecs-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("create test root");
    return root;
}

fn align_up(value: usize, alignment: usize) -> usize
{
    let mask = alignment.saturating_sub(1);
    return value
        .saturating_add(mask)
        .checked_div(alignment)
        .unwrap_or(0)
        .saturating_mul(alignment);
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32)
{
    write_test_range(bytes, offset, &value.to_le_bytes());
}

/// Build a synthetic archive in the real VPP_PC version 4 framing.
fn pack(entries: &[(&str, &[u8])]) -> Vec<u8>
{
    let mut names = Vec::new();
    let mut extensions = Vec::new();
    let mut records = Vec::new();
    for (full_name, data) in entries
    {
        let (name, extension) = match full_name.rsplit_once('.')
        {
            Some((name, extension)) => (name, extension),
            None => (*full_name, ""),
        };
        let name_offset = u32::try_from(names.len()).expect("name offset fits");
        names.extend_from_slice(name.as_bytes());
        names.push(0);
        let extension_offset = u32::try_from(extensions.len()).expect("extension offset fits");
        extensions.extend_from_slice(extension.as_bytes());
        extensions.push(0);
        records.push((name_offset, extension_offset, *data));
    }
    let offsets_len = records.len().saturating_mul(28);
    let names_offset = align_up(0x800usize.saturating_add(offsets_len), 0x800);
    let extensions_offset = align_up(names_offset.saturating_add(names.len()), 0x800);
    let data_offset = align_up(extensions_offset.saturating_add(extensions.len()), 0x800);
    let mut bodies = Vec::new();
    let mut body_offsets = Vec::new();
    for (_, _, data) in &records
    {
        let aligned = align_up(bodies.len(), 16);
        bodies.resize(aligned, 0);
        body_offsets.push(u32::try_from(bodies.len()).expect("body offset fits"));
        bodies.extend_from_slice(data);
    }
    let file_len = data_offset.saturating_add(bodies.len());
    let mut out = vec![0u8; file_len];
    write_u32(&mut out, 0, 0x5189_0ace);
    write_u32(&mut out, 4, 4);
    write_u32(&mut out, 0x14c, 2);
    write_u32(&mut out, 0x154, u32::try_from(records.len()).expect("count fits"));
    write_u32(&mut out, 0x158, u32::try_from(file_len).expect("archive size fits"));
    write_u32(&mut out, 0x15c, u32::try_from(offsets_len).expect("offsets fits"));
    write_u32(&mut out, 0x160, u32::try_from(names.len()).expect("names fits"));
    write_u32(
        &mut out,
        0x164,
        u32::try_from(extensions.len()).expect("extensions fits"),
    );
    write_u32(&mut out, 0x168, u32::try_from(bodies.len()).expect("data fits"));
    write_u32(&mut out, 0x16c, u32::MAX);
    for (index, (name_offset, extension_offset, data)) in records.iter().enumerate()
    {
        let row = 0x800usize.saturating_add(index.saturating_mul(28));
        let body_offset = body_offsets.get(index).copied().unwrap_or(0);
        write_u32(&mut out, row, *name_offset);
        write_u32(&mut out, row.saturating_add(4), *extension_offset);
        write_u32(&mut out, row.saturating_add(8), 0);
        write_u32(&mut out, row.saturating_add(12), body_offset);
        write_u32(
            &mut out,
            row.saturating_add(16),
            u32::try_from(data.len()).expect("entry length fits"),
        );
        write_u32(&mut out, row.saturating_add(20), u32::MAX);
        write_u32(&mut out, row.saturating_add(24), 0);
    }
    write_test_range(&mut out, names_offset, &names);
    write_test_range(&mut out, extensions_offset, &extensions);
    write_test_range(&mut out, data_offset, &bodies);
    return out;
}

fn cts_text(navpoints: &[(&str, f64, f64)]) -> String
{
    let mut text = String::new();
    for (name, x, y) in navpoints
    {
        text.push_str(&format!("$Navpoint: \"{name}\"\n$Pos: <{x} 0.0 {y}>\n"));
    }
    return text;
}

fn place(id: &str, world: [f64; 2]) -> MarkerPosition
{
    return MarkerPosition { id: Some(id.to_string()), world, height: Some(0.0), ..MarkerPosition::default() };
}

#[test]
fn sr2_codecs_read_effective_cts_from_patch_archive_and_loose_file()
{
    let root = temp_root("cts");
    let base = cts_text(&[
        ("cds_sr2_city_01", 1.0, 2.0),
        ("cds_sr2_city_02", 3.0, 4.0),
    ]);
    let patch = cts_text(&[
        ("cds_sr2_city_01", 10.0, 20.0),
        ("cds_sr2_city_02", 30.0, 40.0),
        ("cds_sr2_city_03", 50.0, 60.0),
    ]);
    fs::write(
        root.join("base.vpp_pc"),
        pack(&[("cds_sr2_city.cts", base.as_bytes())]),
    )
    .expect("write base archive");
    fs::write(
        root.join("patch.vpp_pc"),
        pack(&[("cds_sr2_city.cts", patch.as_bytes())]),
    )
    .expect("write patch archive");
    let codecs = CodecSet::of_bundled("saints-row-2");

    let items = codecs
        .item_names("saints-row-2.cts-navpoints", &root, "cds_sr2_city.cts", "cds_sr2_city_")
        .expect("read items")
        .expect("known codec");
    let ids: Vec<&str> = items.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, vec!["cds_sr2_city_01", "cds_sr2_city_02", "cds_sr2_city_03"]);
    let positions = codecs
        .marker_positions("saints-row-2.cds-positions", &root)
        .expect("read positions")
        .expect("known positions");
    assert_eq!(positions.len(), 3);
    assert_eq!(positions.first(), Some(&place("cds_sr2_city_01", [10.0, 20.0])));
    assert_eq!(positions.last(), Some(&place("cds_sr2_city_03", [50.0, 60.0])));

    let loose = cts_text(&[
        ("cds_sr2_city_01", 100.0, 200.0),
        ("cds_sr2_city_02", 300.0, 400.0),
    ]);
    let mods = root.join("Mods");
    fs::create_dir_all(&mods).expect("create Mods folder");
    fs::write(mods.join("cds_sr2_city.cts"), loose).expect("write loose cts");
    let loose_positions = codecs
        .marker_positions("saints-row-2.cds-positions", &root)
        .expect("read loose positions")
        .expect("known positions");
    assert_eq!(
        loose_positions,
        vec![
            place("cds_sr2_city_01", [100.0, 200.0]),
            place("cds_sr2_city_02", [300.0, 400.0]),
        ]
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn sr2_codecs_report_missing_files_and_refuse_non_v4_or_compressed_archives()
{
    let root = temp_root("errors");
    let codecs = CodecSet::of_bundled("saints-row-2");
    let missing = codecs
        .item_names("saints-row-2.cts-navpoints", &root, "cds_sr2_city.cts", "cds_sr2_city_")
        .expect_err("missing effective file is reported");
    assert!(missing.to_string().contains("sandbox:"), "{missing}");

    let base = cts_text(&[("cds_sr2_city_01", 1.0, 2.0)]);
    let valid = pack(&[("cds_sr2_city.cts", base.as_bytes())]);
    let archive = root.join("bad.vpp_pc");
    fs::write(&archive, &valid).expect("write archive");

    let mut compressed = valid.clone();
    write_u32(&mut compressed, 0x16c, 12);
    fs::write(&archive, &compressed).expect("write compressed archive");
    let error = codecs
        .item_names("saints-row-2.cts-navpoints", &root, "cds_sr2_city.cts", "cds_sr2_city_")
        .expect_err("compressed archive refused");
    assert!(error.to_string().contains("sandbox:"), "{error}");

    let mut compressed_entry = valid.clone();
    write_u32(&mut compressed_entry, 0x800usize.saturating_add(20), 12);
    fs::write(&archive, &compressed_entry).expect("write compressed entry");
    let error = codecs
        .item_names("saints-row-2.cts-navpoints", &root, "cds_sr2_city.cts", "cds_sr2_city_")
        .expect_err("compressed entry refused");
    assert!(error.to_string().contains("sandbox:"), "{error}");

    let mut wrong_version = valid.clone();
    write_u32(&mut wrong_version, 4, 3);
    fs::write(&archive, &wrong_version).expect("write wrong version");
    let error = codecs
        .item_names("saints-row-2.cts-navpoints", &root, "cds_sr2_city.cts", "cds_sr2_city_")
        .expect_err("wrong version refused");
    assert!(error.to_string().contains("sandbox:"), "{error}");
    fs::remove_dir_all(&root).expect("remove test root");
}

/// A checklist whose items a codec reads from the install, and whose state the
/// save layout does not describe.
const CDS_FROM_THE_INSTALL: &str = r#"
[game_percent]
field = "progress.percent_complete"

[[category]]
id = "cds"
name = "CDs"
items = { from = "codec", codec = "saints-row-2.cts-navpoints", file = "cds_sr2_city.cts", prefix = "cds_sr2_city_" }
state = { array = "collectibles.not_described" }
"#;

#[test]
fn sr2_codecs_progress_uses_effective_navpoints_and_keeps_cds_state_unknown()
{
    let root = temp_root("progress");
    let install = root.join("install");
    fs::create_dir_all(&install).expect("create install root");
    let cts = cts_text(&[
        ("cds_sr2_city_01", 10.0, 20.0),
        ("cds_sr2_city_02", 30.0, 40.0),
        ("other_navpoint", 50.0, 60.0),
    ]);
    fs::write(
        install.join("base.vpp_pc"),
        pack(&[("cds_sr2_city.cts", cts.as_bytes())]),
    )
    .expect("write navpoint archive");
    let manifest = crate::test_support::repository_root();
    let layout_text = fs::read_to_string(
        manifest.join("packages").join("saints-row-2").join("save-layout.toml"),
    )
    .expect("read SR2 save layout");
    let save_bytes = fs::read(
        manifest
            .join("packages")
            .join("saints-row-2")
            .join("fixtures")
            .join("sample.bbsave"),
    )
    .expect("read SR2 fixture");
    let codecs = CodecSet::of_bundled("saints-row-2");
    let progress = parse_progress_with_codecs(CDS_FROM_THE_INSTALL, Some(&codecs), Some(&install))
        .expect("parse SR2 progress");
    assert_eq!(progress.game_percent_field.as_deref(), Some("progress.percent_complete"));
    assert_eq!(progress.categories.len(), 1);
    let cds = progress.categories.first().expect("cds category");
    let ids: Vec<&str> = cds.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, vec!["cds_sr2_city_01", "cds_sr2_city_02"]);

    let layout = parse_save_layout(&layout_text).expect("parse SR2 save layout");
    let size = u64::try_from(save_bytes.len()).expect("fixture size fits");
    let save_format = layout
        .match_file("sample.bbsave", size)
        .expect("layout matches fixture");
    let annotated = save_format.interpret(&save_bytes).expect("interpret fixture");
    let report = evaluate_progress(&progress, &annotated, &ManualMarks::default());
    assert_eq!(report.game_percent, Some(serde_json::json!(36)));
    let cds_report = report.categories.first().expect("cds report");
    assert_eq!(cds_report.total, 2);
    assert_eq!(cds_report.done, 0);
    assert_eq!(cds_report.unknown, 2);
    assert_eq!(cds_report.missing, 0);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn sr2_codecs_decode_real_gekv_dxt1_map_texture()
{
    let root = temp_root("gekv");
    let mut header = vec![0u8; 0x5e];
    write_test_range(&mut header, 0, b"GEKV");
    write_u32(&mut header, 4, 10);
    write_u32(&mut header, 0x08, 0x5e);
    write_u32(&mut header, 0x0c, 8);
    write_test_range(&mut header, 0x1c, &2u16.to_le_bytes());
    write_test_range(&mut header, 0x1e, &2u16.to_le_bytes());
    write_test_range(&mut header, 0x20, &400u16.to_le_bytes());
    let mut pixels = vec![0u8; 8];
    write_test_range(&mut pixels, 0, &0xF800u16.to_le_bytes());
    fs::write(
        root.join("pegs.vpp_pc"),
        pack(&[("ui_map_world_city.peg_pc", &header)]),
    )
    .expect("write header archive");
    fs::write(
        root.join("chunks4.vpp_pc"),
        pack(&[("ui_map_world_city.g_peg_pc", &pixels)]),
    )
    .expect("write pixel archive");
    let codecs = CodecSet::of_bundled("saints-row-2");
    let image = codecs
        .map_image(
            "saints-row-2.peg-pc",
            &root,
            None,
            Some("ui_map_world_city"),
        )
        .expect("decode image")
        .expect("image present");
    assert_eq!(image.width, 2);
    assert_eq!(image.height, 2);
    assert_eq!(image.rgba, vec![255, 0, 0, 255].repeat(4));
    assert!(
        codecs
            .source_identity(
                "saints-row-2.peg-pc",
                &root,
                None,
                Some("ui_map_world_city")
            )
            .expect("identity")
            .is_some()
    );
    let missing_name = codecs
        .map_image("saints-row-2.peg-pc", &root, None, None)
        .expect_err("name is required");
    assert!(missing_name.to_string().contains("sandbox:"), "{missing_name}");

    write_test_range(&mut header, 0x20, &401u16.to_le_bytes());
    fs::write(
        root.join("pegs.vpp_pc"),
        pack(&[("ui_map_world_city.peg_pc", &header)]),
    )
    .expect("write unsupported header");
    let unsupported = codecs
        .map_image(
            "saints-row-2.peg-pc",
            &root,
            None,
            Some("ui_map_world_city"),
        )
        .expect_err("unsupported pixel format");
    assert!(unsupported.to_string().contains("sandbox:"), "{unsupported}");
    fs::remove_dir_all(&root).expect("remove test root");
}

fn write_test_range(bytes: &mut [u8], offset: usize, data: &[u8])
{
    let end = offset.checked_add(data.len()).expect("range end fits");
    bytes
        .get_mut(offset..end)
        .expect("test buffer range")
        .copy_from_slice(data);
}

#[test]
fn sr2_codecs_check_real_game_roots_when_requested()
{
    let Some(roots) = env::var_os("SA_MOD_MANAGER_REAL_SR2_ROOTS") else
    {
        eprintln!("sr2_codecs: skipped (SA_MOD_MANAGER_REAL_SR2_ROOTS is not set)");
        return;
    };
    let roots: Vec<PathBuf> = env::split_paths(&roots)
        .filter(|root| !root.as_os_str().is_empty())
        .collect();
    assert!(!roots.is_empty(), "SA_MOD_MANAGER_REAL_SR2_ROOTS has no roots");
    let codecs = CodecSet::of_bundled("saints-row-2");
    for root in roots
    {
        let source = sa_mod_manager_volition_codecs::saints_row_2::vpp::effective_file_source(&root, "cds_sr2_city.cts")
            .expect("inspect effective source")
            .expect("cds file has an effective source");
        let items = codecs
            .item_names("saints-row-2.cts-navpoints", &root, "cds_sr2_city.cts", "cds_sr2_city_")
            .expect("read CDs")
            .expect("known codec")
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<String>>();
        let image = codecs
            .map_image(
                "saints-row-2.peg-pc",
                &root,
                None,
                Some("ui_map_world_city"),
            )
            .expect("decode map")
            .expect("map image present");
        println!(
            "sr2_codecs real check: {} cts source {source}, {} CD(s), map {}x{}",
            root.display(),
            items.len(),
            image.width,
            image.height
        );
        assert_eq!(items.len(), 50, "expected 50 CDs in {}", root.display());
        assert_eq!(items.first().map(String::as_str), Some("cds_sr2_city_01"));
        assert_eq!(items.last().map(String::as_str), Some("cds_sr2_city_50"));
        assert_eq!(image.width, 2048);
        assert_eq!(image.height, 2048);
        assert_eq!(image.rgba.len(), 2048 * 2048 * 4);
    }
}
