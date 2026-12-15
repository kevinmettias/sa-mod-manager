use crate::adapter_codecs::CodecSet;
use crate::capabilities::parse_save_layout;
use crate::capabilities::progress::{
    ManualMarks, evaluate_progress, parse_progress_with_codecs,
};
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

fn pack(entries: &[(&str, &[u8])]) -> Vec<u8>
{
    let mut out = b"VPPC".to_vec();
    out.extend_from_slice(&u32::try_from(entries.len()).expect("count fits").to_le_bytes());
    for (name, data) in entries
    {
        out.extend_from_slice(&u32::try_from(name.len()).expect("name fits").to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&u32::try_from(data.len()).expect("data fits").to_le_bytes());
        out.extend_from_slice(data);
    }
    return out;
}

fn cts_text(navpoints: &[(&str, f64, f64)]) -> String
{
    let mut text = String::new();
    for (name, x, y) in navpoints
    {
        text.push_str(&format!("$Navpoint {name}\n$Pos: {x} {y} 0.0\n"));
    }
    return text;
}

#[test]
fn sr2_codecs_read_effective_cts_from_patch_archive_and_loose_file()
{
    let root = temp_root("cts");
    let packfiles = root.join("packfiles").join("pc");
    fs::create_dir_all(&packfiles).expect("create packfiles");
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
        packfiles.join("base.vpp_pc"),
        pack(&[("cds_sr2_city.cts", base.as_bytes())]),
    )
    .expect("write base archive");
    fs::write(
        packfiles.join("patch.vpp_pc"),
        pack(&[("cds_sr2_city.cts", patch.as_bytes())]),
    )
    .expect("write patch archive");
    let codecs = CodecSet::new();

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
    assert_eq!(positions.first(), Some(&[10.0, 20.0]));
    assert_eq!(positions.last(), Some(&[50.0, 60.0]));

    let loose = cts_text(&[
        ("cds_sr2_city_01", 100.0, 200.0),
        ("cds_sr2_city_02", 300.0, 400.0),
    ]);
    fs::write(packfiles.join("cds_sr2_city.cts"), loose).expect("write loose cts");
    let loose_positions = codecs
        .marker_positions("saints-row-2.cds-positions", &root)
        .expect("read loose positions")
        .expect("known positions");
    assert_eq!(loose_positions, vec![[100.0, 200.0], [300.0, 400.0]]);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn sr2_codecs_read_synthetic_peg_pc_texture_and_identity()
{
    let root = temp_root("peg");
    let packfiles = root.join("packfiles").join("pc");
    fs::create_dir_all(&packfiles).expect("create packfiles");
    let mut texture = b"PEGC".to_vec();
    texture.extend_from_slice(&2u32.to_le_bytes());
    texture.extend_from_slice(&2u32.to_le_bytes());
    let pixels = vec![
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
    ];
    texture.extend_from_slice(&pixels);
    fs::write(
        packfiles.join("base.vpp_pc"),
        pack(&[("pause_map.peg_pc", &texture)]),
    )
    .expect("write texture archive");
    let codecs = CodecSet::new();

    let image = codecs
        .map_image("saints-row-2.peg-pc", &root, None)
        .expect("read texture")
        .expect("texture present");
    assert_eq!(image.width, 2);
    assert_eq!(image.height, 2);
    assert_eq!(image.rgba, pixels);
    assert!(
        codecs
            .source_identity("saints-row-2.peg-pc", &root, None)
            .expect("identity")
            .is_some()
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn sr2_codecs_progress_uses_effective_navpoints_and_keeps_cds_state_unknown()
{
    let root = temp_root("progress");
    let install = root.join("install");
    let packfiles = install.join("packfiles").join("pc");
    fs::create_dir_all(&packfiles).expect("create install packfiles");
    let cts = cts_text(&[
        ("cds_sr2_city_01", 10.0, 20.0),
        ("cds_sr2_city_02", 30.0, 40.0),
        ("other_navpoint", 50.0, 60.0),
    ]);
    fs::write(
        packfiles.join("base.vpp_pc"),
        pack(&[("cds_sr2_city.cts", cts.as_bytes())]),
    )
    .expect("write navpoint archive");
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let progress_text = fs::read_to_string(
        manifest.join("packages").join("saints-row-2").join("progress.toml"),
    )
    .expect("read SR2 progress.toml");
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
    let codecs = CodecSet::new();
    let progress = parse_progress_with_codecs(&progress_text, Some(&codecs), Some(&install))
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
