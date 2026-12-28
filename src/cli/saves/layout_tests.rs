use crate::capabilities::parse_save_layout;
use crate::capabilities::save_layout::UsedPackage;
use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout, Confidence, Endian};
use crate::prelude::*;
use crate::workspace::save_editing::route::{SaveCommandRoute, SaveRoute, load_route, resolve_save_command_route, route_from_layout};
use crate::workspace::save_editing::display::display_field;
use crate::workspace::save_write::OpenedSave;
use crate::workspace::save_editing::edit::{LayoutPatchOptions, LayoutPatchRequest, edit_layout_save};

fn repo_path(parts: &[&str]) -> PathBuf
{
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for part in parts
    {
        path = path.join(part);
    }
    return path;
}

fn sr2_route() -> SaveRoute
{
    let layout_path = repo_path(&["packages", "saints-row-2", "save-layout.toml"]);
    let text = fs::read_to_string(&layout_path).expect("read the SR2 save layout");
    let layout = parse_save_layout(&text).expect("parse the SR2 save layout");
    let package = UsedPackage {
        id: "saints-row-2".to_string(),
        version: "0.1.0".to_string(),
        content_identity: "sha256:fixture".to_string(),
    };
    return route_from_layout(layout, "sample.bbsave", 240_472, package)
        .expect("the SR2 layout matches the fixture");
}

fn fixture_bytes() -> Vec<u8>
{
    let path = repo_path(&["packages", "saints-row-2", "fixtures", "sample.bbsave"]);
    return fs::read(&path).expect("read the SR2 fixture");
}

fn annotated_field<'a>(layout: &'a AnnotatedLayout, path: &str) -> &'a AnnotatedField
{
    return layout
        .fields
        .iter()
        .find(|field| field.path == path)
        .expect("annotated field exists");
}

fn temp_root(name: &str) -> PathBuf
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-sr2-layout-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("create test root");
    return root;
}

/// A layout that describes any `*.career` file as one byte of money.
const CAREER_LAYOUT: &str = r#"
[[format]]
id = "career"
match = { name_glob = "*.career" }
route = true
endian = "little"

[[format.field]]
path = "money"
at = 0
type = "u8"
"#;

#[test]
fn a_save_two_games_describe_is_read_by_the_game_the_user_names()
{
    let root = temp_root("two-games");
    let ids = ["alpha-game", "beta-game"];
    for id in ids
    {
        let game = crate::test_support::StubGame {
            id,
            operations: &["save_codec"],
            needle: "",
            accepted: "{}",
            refused: "{}",
            capabilities: &[("save-layout", CAREER_LAYOUT)],
        };
        game.write(&root.join("packages"));
        game.install(&root.join(id));
    }
    let packages = crate::test_support::AddedPackages::load(&root.join("packages"));
    let save = root.join("one.career");

    let error = resolve_save_command_route(&save, &[7], None)
        .err()
        .expect("two layouts match")
        .to_string();
    for part in ["alpha-game", "beta-game", "--game <game folder>"]
    {
        assert!(error.contains(part), "`{part}` in {error}");
    }
    assert!(load_route(&save, &[7], None).is_err(), "the read-only views refuse it as well");
    for id in ids
    {
        let game = root.join(id);
        let SaveCommandRoute::Interpreter(route) =
            resolve_save_command_route(&save, &[7], Some(&game)).expect("the game settles it")
        else
        {
            panic!("the format is routed to the interpreter");
        };
        assert_eq!(route.package.id, id);
        let viewed = load_route(&save, &[7], Some(&game)).expect("the game settles it");
        assert_eq!(viewed.expect("the layout matches").package.id, id);
    }
    drop(packages);
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn sr2_save_layout_interprets_the_fixture_with_literal_values()
{
    let bytes = fixture_bytes();
    let route = sr2_route();
    let annotated = route.interpret(&bytes).expect("interpret the SR2 fixture");

    assert_eq!(annotated.format, "bbsave");
    assert_eq!(annotated.endian, Endian::Little);
    assert_eq!(annotated.file_size, 240_472);
    assert_eq!(annotated.struct_size, Some(0x3AC00));
    assert_eq!(
        annotated.package.as_ref().map(|package| package.id.as_str()),
        Some("saints-row-2")
    );

    let checksum = annotated.checksum.as_ref().expect("SR2 checksum");
    assert_eq!(checksum.algorithm, "crc32");
    assert_eq!(checksum.covers.from, 0x4);
    assert_eq!(checksum.covers.to, 0x3AC00);
    assert_eq!(checksum.store.from, 0x0);
    assert_eq!(checksum.store.to, 0x4);
    assert_eq!(checksum.stored, 0x79BB_1FB2);
    assert_eq!(checksum.recomputed, 0x79BB_1FB2);
    assert!(checksum.verified);

    assert_eq!(
        annotated_field(&annotated, "header.version").value,
        serde_json::json!(108)
    );
    assert_eq!(
        annotated_field(&annotated, "header.date").value,
        serde_json::json!("12.10.26")
    );
    assert_eq!(
        annotated_field(&annotated, "header.zone_name").value,
        serde_json::json!("sr2_city")
    );
    assert_eq!(
        annotated_field(&annotated, "header.current_mission").value,
        serde_json::json!(5)
    );
    assert_eq!(
        annotated_field(&annotated, "progress.percent_complete").value,
        serde_json::json!(36)
    );
    assert_eq!(
        annotated_field(&annotated, "header.flag_0xa8").value,
        serde_json::json!(7)
    );
    assert_eq!(
        annotated_field(&annotated, "header.coop_flag").value,
        serde_json::json!(1)
    );

    let cash = annotated_field(&annotated, "player.cash");
    assert_eq!(cash.offset, 0xB4);
    assert_eq!(cash.length, 4);
    assert_eq!(cash.raw_bytes, vec![0x83, 0x09, 0x41, 0x00]);
    assert_eq!(
        cash.value
            .as_f64()
            .expect("cash is a number")
            .total_cmp(&42_622.75),
        std::cmp::Ordering::Equal
    );
    assert_eq!(cash.unit, "USD");
    assert_eq!(cash.confidence, Confidence::Verified);
    assert_eq!(
        cash.scale.map(|scale| scale.total_cmp(&0.01)),
        Some(std::cmp::Ordering::Equal)
    );
    let edit = cash.edit.as_ref().expect("cash edit bounds");
    assert_eq!(edit.min, Some(serde_json::Number::from(-2_000_000_000)));
    assert_eq!(edit.max, Some(serde_json::Number::from(2_000_000_000)));
    assert!(!cash.in_file_name);

    let percent = annotated_field(&annotated, "progress.percent_complete");
    assert_eq!(percent.confidence, Confidence::Verified);
    assert!(percent.edit.is_none());

    let world_objects = annotated
        .regions
        .iter()
        .find(|region| region.path == "section.16.world_objects")
        .expect("world objects region");
    assert_eq!(world_objects.from, 0x39B88);
    assert_eq!(world_objects.to, 0x39C75);
    assert_eq!(world_objects.category, "collectible");
}

#[test]
fn sr2_save_layout_displays_scaled_values_to_the_scales_decimals()
{
    let bytes = fixture_bytes();
    let route = sr2_route();
    let annotated = route.interpret(&bytes).expect("interpret the SR2 fixture");
    let mut cash = annotated_field(&annotated, "player.cash").clone();
    cash.value = serde_json::json!(61_791.0);

    assert_eq!(display_field(&cash), "61791.00");
}

#[test]
fn sr2_save_layout_patches_cash_with_literal_crc_backup_and_boundary_checks()
{
    let root = temp_root("patch");
    let route = sr2_route();
    let original = fixture_bytes();
    let source = root.join("sample.bbsave");
    fs::write(&source, &original).expect("write source fixture");
    let backup_dir = root.join("backups");

    let edits = vec![("player.cash".to_string(), "85600.50".to_string())];
    let request = LayoutPatchRequest {
        opened: OpenedSave::file(&source, &original),
        route: &route,
        edits: &edits,
        marks: &[],
        options: LayoutPatchOptions {
            output: None,
            backup_dir: Some(backup_dir),
            ..LayoutPatchOptions::default()
        },
    };
    let report = edit_layout_save(&request).expect("patch player.cash");

    assert!(report.checksum_ok);
    assert_eq!(report.changes.len(), 1);
    let change = report.changes.first().expect("one change");
    assert_eq!(change.address, "player.cash");
    assert_eq!(change.old, "42622.75");
    assert_eq!(change.new, "85600.50");
    let backup = report.backup.as_deref().expect("in-place backup recorded");
    assert_eq!(fs::read(backup).expect("read backup"), original);

    let edited = fs::read(&source).expect("read patched save");
    assert_eq!(edited.len(), 240_472);
    assert_eq!(edited.get(..4), Some([0x96, 0x51, 0xDE, 0x1F].as_slice()));
    let annotated = route.interpret(&edited).expect("reinterpret patched save");
    let checksum = annotated.checksum.as_ref().expect("patched checksum");
    assert_eq!(checksum.stored, 0x1FDE_5196);
    assert_eq!(checksum.recomputed, 0x1FDE_5196);
    assert!(checksum.verified);
    let cash = annotated_field(&annotated, "player.cash");
    assert_eq!(
        cash.value
            .as_f64()
            .expect("cash is a number")
            .total_cmp(&85_600.5),
        std::cmp::Ordering::Equal
    );
    assert_eq!(
        annotated_field(&annotated, "progress.percent_complete").value,
        serde_json::json!(36)
    );
    assert_eq!(
        annotated_field(&annotated, "header.date").value,
        serde_json::json!("12.10.26")
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn sr2_save_layout_patch_refuses_read_only_bounds_and_writes_derived()
{
    let root = temp_root("refusals");
    let route = sr2_route();
    let original = fixture_bytes();
    let refused_source = root.join("refused.bbsave");
    fs::write(&refused_source, &original).expect("write refusal source");
    let percent_edits = vec![("progress.percent_complete".to_string(), "40".to_string())];
    let percent_request = LayoutPatchRequest {
        opened: OpenedSave::file(&refused_source, &original),
        route: &route,
        edits: &percent_edits,
        marks: &[],
        options: LayoutPatchOptions {
            output: None,
            backup_dir: None,
            ..LayoutPatchOptions::default()
        },
    };
    let error = edit_layout_save(&percent_request).expect_err("read-only progress field is refused");
    assert!(error.to_string().contains("read-only"), "{error}");

    let too_much = vec![("player.cash".to_string(), "30000000".to_string())];
    let too_much_request = LayoutPatchRequest {
        opened: OpenedSave::file(&refused_source, &original),
        route: &route,
        edits: &too_much,
        marks: &[],
        options: LayoutPatchOptions {
            output: None,
            backup_dir: None,
            ..LayoutPatchOptions::default()
        },
    };
    let error = edit_layout_save(&too_much_request).expect_err("cash above the edit maximum is refused");
    assert!(error.to_string().contains("takes at most 20000000.00, and 30000000 is more"), "{error}");
    assert_eq!(fs::read(&refused_source).expect("read refused source"), original);

    let derived = root.join("derived.bbsave");
    let derived_edits = vec![("player.cash".to_string(), "123.45".to_string())];
    let derived_request = LayoutPatchRequest {
        opened: OpenedSave::file(&refused_source, &original),
        route: &route,
        edits: &derived_edits,
        marks: &[],
        options: LayoutPatchOptions {
            output: Some(derived.clone()),
            backup_dir: None,
            ..LayoutPatchOptions::default()
        },
    };
    let derived_report = edit_layout_save(&derived_request).expect("write derived save");
    assert!(derived_report.backup.is_none());
    assert_eq!(fs::read(&refused_source).expect("source untouched"), original);
    let derived_bytes = fs::read(&derived).expect("read derived save");
    let derived_layout = route.interpret(&derived_bytes).expect("interpret derived save");
    assert!(derived_layout.checksum.as_ref().expect("checksum").verified);
    let derived_cash = annotated_field(&derived_layout, "player.cash");
    assert_eq!(
        derived_cash
            .value
            .as_f64()
            .expect("cash is a number")
            .total_cmp(&123.45),
        std::cmp::Ordering::Equal
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn sr2_save_layout_real_saves_verify_every_crc_when_requested()
{
    let Some(folder) = env::var_os("SA_MOD_MANAGER_REAL_SR2_SAVES")
        .filter(|value| !value.is_empty())
    else
    {
        eprintln!("sr2_save_layout: skipped (SA_MOD_MANAGER_REAL_SR2_SAVES is not set)");
        return;
    };
    let directory = PathBuf::from(folder);
    let route = sr2_route();
    let entries = fs::read_dir(&directory).expect("read the real saves folder");
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("bbsave"))
        })
        .collect();
    paths.sort();
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for path in paths
    {
        let bytes = fs::read(&path).expect("read a real save");
        let annotated = route.interpret(&bytes).expect("interpret a real save");
        let verified = annotated
            .checksum
            .as_ref()
            .is_some_and(|checksum| checksum.verified);
        if !verified
        {
            failures.push(path.display().to_string());
        }
        checked = checked.saturating_add(1);
    }
    assert!(checked > 0, "no .bbsave was checked in {}", directory.display());
    assert!(failures.is_empty(), "stored CRC did not verify for: {failures:?}");
    println!("sr2_save_layout: verified {checked} real save(s) in {}", directory.display());
}

#[test]
fn sr2_save_layout_renames_the_file_for_an_in_file_name_field()
{
    let text = r#"
[[format]]
id = "named"
match = { name_glob = "save-*.bin" }
endian = "little"

[[format.field]]
path = "label"
at = 0
type = "ascii"
length = 4
category = "header"
confidence = "documented"
source = "synthetic"
edit = { min = 0, max = 1 }
in_file_name = true
"#;
    let layout = parse_save_layout(text).expect("parse the synthetic layout");
    let package = UsedPackage {
        id: "demo".to_string(),
        version: "0.1.0".to_string(),
        content_identity: "sha256:demo".to_string(),
    };
    let route = route_from_layout(layout, "save-old.bin", 8, package).expect("route matches");
    let root = temp_root("rename");
    let source = root.join("save-old.bin");
    let original = vec![b'o', b'l', b'd', 0, 0, 0, 0, 0];
    fs::write(&source, &original).expect("write rename source");
    let edits = vec![("label".to_string(), "new".to_string())];

    let request = LayoutPatchRequest {
        opened: OpenedSave::file(&source, &original),
        route: &route,
        edits: &edits,
        marks: &[],
        options: LayoutPatchOptions {
            output: None,
            backup_dir: Some(root.join("backups")),
            ..LayoutPatchOptions::default()
        },
    };
    let report = edit_layout_save(&request).expect("rename after edit");

    let destination = root.join("save-new.bin");
    assert_eq!(PathBuf::from(&report.output), destination);
    assert!(destination.is_file());
    assert!(!source.exists());
    assert_eq!(fs::read(&destination).expect("read renamed save"), vec![b'n', b'e', b'w', 0, 0, 0, 0, 0]);
    assert_eq!(fs::read(report.backup.as_deref().expect("backup")).expect("read backup"), original);
    fs::remove_dir_all(&root).expect("remove test root");
}

/// The game adds one to its own total when a stunt is found, so the editor does
/// too, by as many as the edits find or lose.
#[test]
fn sr2_save_layout_moves_the_saves_own_total_with_the_stunts_it_counts()
{
    const TOTAL: &str = "collectibles.stunt_jumps_found";
    let root = temp_root("totals");
    let route = sr2_route();
    let mut original = fixture_bytes();
    let blank = route.interpret(&original).expect("interpret the fixture");
    let mut put = |path: &str, bytes: &[u8]| {
        let at = annotated_field(&blank, path).offset;
        original.get_mut(at..at.saturating_add(bytes.len())).expect("inside the save").copy_from_slice(bytes);
    };
    // The hashes of the first two stunt jumps in the checklist.
    put("triggers.records[3].name_hash", &0xF491_5DDFu32.to_le_bytes());
    put("triggers.records[4].name_hash", &0x8396_6D49u32.to_le_bytes());
    put(TOTAL, &7u32.to_le_bytes());
    route.write_checksum(&mut original).expect("checksum");
    let source = root.join("sample.bbsave");
    fs::write(&source, &original).expect("write source fixture");

    let patch = |edits: &[(&str, &str)]| {
        let edits: Vec<(String, String)> =
            edits.iter().map(|(path, value)| return (path.to_string(), value.to_string())).collect();
        let options = LayoutPatchOptions { output: Some(root.join("edited.bbsave")), ..LayoutPatchOptions::default() };
        let request = LayoutPatchRequest { opened: OpenedSave::file(&source, &original), route: &route, edits: &edits, marks: &[], options };
        let report = edit_layout_save(&request).expect("patch");
        fs::remove_file(root.join("edited.bbsave")).expect("remove the edited save");
        assert!(report.checksum_ok);
        return report.changes.into_iter().map(|change| return (change.address, change.new)).collect::<BTreeMap<_, _>>();
    };
    let both = patch(&[("triggers.records[3].done", "1"), ("triggers.records[4].done", "1")]);
    assert_eq!(both.get(TOTAL).map(String::as_str), Some("9"), "{both:?}");
    let same = patch(&[("triggers.records[3].done", "0"), ("player.cash", "5")]);
    assert_eq!(same.len(), 1, "nothing was found, and only the cash changes: {same:?}");
    let other = patch(&[("player.cash", "5")]);
    assert_eq!(other.len(), 1, "{other:?}");
    fs::remove_dir_all(&root).expect("remove test root");
}
