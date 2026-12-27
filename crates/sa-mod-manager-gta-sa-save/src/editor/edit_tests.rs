use super::*;
use crate::prelude::FixtureValue;
use crate::prelude::unix_now;
use crate::editor::address::resolve;
use crate::editor::edit::edit_save;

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
    let fixture = super::fixture::sample_save_for_editing();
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
    let decimal = resolve(&save, "block.16.u32.328").fixture("raw stat by a decimal offset");
    assert_eq!(decimal.read(&save.bytes), Some("77".to_string()));
    assert!(resolve(&save, "block.16.u32.stat").is_err());
}

#[test]
fn an_index_in_brackets_names_the_same_field()
{
    let fixture = super::fixture::sample_save_for_editing();
    let save = SaSaveFile::parse(fixture).fixture("parse");
    for (bracketed, dotted, value) in [
        ("tags[4]", "tags.4", "136"),
        ("stats.int[0]", "stats.int.0", "77"),
        ("stunt_jump[0].completed", "stunt_jump.0.completed", "true"),
        ("pickup[0].type", "pickup.0.type", "20"),
        ("zone.pop[0].gang_1", "zone.pop.0.gang.1", "30"),
        ("shopping.price[1].price", "shopping.price.1.price", "750"),
        ("player[0].model", "player.0.model", "299"),
    ]
    {
        let field = resolve(&save, bracketed).fixture(bracketed);
        assert_eq!(field.address, bracketed, "a report repeats the address as it was given");
        assert_eq!(field.offset, resolve(&save, dotted).fixture(dotted).offset, "{bracketed}");
        assert_eq!(field.read(&save.bytes).as_deref(), Some(value), "{bracketed}");
    }
    assert!(resolve(&save, "zone.pop[0].gang_10").is_err(), "there are ten gangs");
    assert!(resolve(&save, "zone.pop[0].gang_one").is_err());
}

#[test]
fn the_shopping_flags_stand_after_the_changed_prices()
{
    let fixture = super::fixture::sample_save_for_editing();
    let save = SaSaveFile::parse(fixture).fixture("parse");
    let read = |address: &str| {
        return resolve(&save, address).ok().and_then(|field| return field.read(&save.bytes));
    };
    assert_eq!(read("shopping.count").as_deref(), Some("2"));
    assert_eq!(read("shopping.price.1.item").as_deref(), Some("49374"));
    assert_eq!(read("shopping.size").as_deref(), Some("4"));
    assert_eq!(read("shopping.flag.1").as_deref(), Some("1"));
    assert_eq!(read("shopping.flag.4"), None);
    assert_eq!(read("shopping.price.2.item"), None);
}

#[test]
fn applies_edits_refreshes_checksum_and_round_trips()
{
    let fixture = super::fixture::sample_save_for_editing();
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
    let original = super::fixture::sample_save_for_editing();
    std::fs::write(&path, &original).fixture("write fixture save");
    let backup_dir = root.join("backups");
    let report = edit_save(
        &path,
        None,
        Some(&backup_dir),
        &root.join("default-backups"),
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
        &root.join("default-backups"),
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
