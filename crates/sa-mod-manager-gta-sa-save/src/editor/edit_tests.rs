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

/// What the save holds at `address`, or why it does not have it.
fn value_at(save: &SaSaveFile, address: &str) -> Result<String, String>
{
    let field = resolve(save, address).map_err(|error| return error.to_string())?;
    return field.read(&save.bytes).ok_or_else(|| return "it cannot be read".to_string());
}

fn edited(edits: &[(&str, &str)]) -> Result<SaSaveFile, String>
{
    let mut save = SaSaveFile::parse(super::fixture::sample_save_for_editing()).fixture("parse");
    let edits: Vec<(String, String)> =
        edits.iter().map(|(address, value)| return ((*address).to_string(), (*value).to_string())).collect();
    super::edit::apply_edits(&mut save, &edits).map_err(|error| return error.to_string())?;
    return Ok(save);
}

#[test]
fn a_value_that_a_field_cannot_hold_is_told_with_what_it_takes()
{
    let refused = |address: &str, value: &str| return edited(&[(address, value)]).expect_err("it does not fit");
    let money = refused("player_info.money", "999999999999");
    assert!(money.contains("player_info.money takes whole numbers from -2147483648 to 2147483647, and not `999999999999`"), "{money}");
    let hour = refused("header.hour", "-1");
    assert!(hour.contains("header.hour takes whole numbers from 0 to 255"), "{hour}");
}

#[test]
fn a_script_thread_is_one_that_the_script_block_holds()
{
    let threads = 2usize;
    let globals = 8usize;
    let mut script = vec![0u8; 4 + globals + 0x906 + threads * 0x106];
    let mut put = |at: usize, value: usize| {
        let value = u32::try_from(value).fixture("a small number").to_le_bytes();
        script.get_mut(at..at + 4).fixture("inside the block").copy_from_slice(&value);
    };
    put(0, globals);
    put(4 + globals + 0x902, threads);
    put(4 + globals + 0x906 + 0x106 + 0x16, 77);
    let save = SaSaveFile::parse(super::fixture::sample_save_for_editing()).fixture("parse");
    let bytes = super::rebuild::replace_block_payload(&save, 1, &script).fixture("a script with threads");
    let mut save = SaSaveFile::parse(bytes).fixture("parse the script");
    assert_eq!(value_at(&save, "script.thread.1.ip").as_deref(), Ok("77"));
    let refused = value_at(&save, "script.thread.2.ip").expect_err("there are two");
    assert!(refused.contains("thread 2 does not exist; the save holds 2"), "{refused}");
    let listed = super::address::enumerate(&save);
    assert_eq!(listed.iter().filter(|field| return field.address.starts_with("script.thread.")).count(), 24);
    let before = save.bytes.clone();
    let beyond = [("script.thread.40.ip".to_string(), "5".to_string())];
    assert!(super::edit::apply_edits(&mut save, &beyond).is_err());
    assert!(save.bytes == before, "nothing of another block was written");
}

#[test]
fn a_field_lies_in_its_block_whole()
{
    let save = SaSaveFile::parse(super::fixture::sample_save_for_editing()).fixture("parse");
    let info = |offset: usize| {
        return super::schema::field(&save, "player_info.beyond", 15, offset, super::address::FieldKind::U32, 0);
    };
    assert!(info(0x28).is_ok(), "the last four bytes");
    let refused = info(0x29).expect_err("one byte is of the next block").to_string();
    assert!(refused.contains("lies past block 15's 44 byte(s)"), "{refused}");
    for listed in super::address::enumerate(&save)
    {
        let field = resolve(&save, &listed.address).fixture("a listed field");
        let block = save.blocks.get(field.block).fixture("its block");
        assert!((block.payload_offset..block.payload_offset + block.length).contains(&field.offset), "{}", listed.address);
    }
}

#[test]
fn the_shopping_block_grows_and_shrinks_with_its_flags()
{
    let whole = SaSaveFile::parse(super::fixture::sample_save_for_editing()).fixture("parse");
    let length = |save: &SaSaveFile| return save.blocks.get(22).map(|block| return (block.length, block.gap_after.len()));
    assert_eq!(length(&whole), Some((28, 0)));
    let shorter = edited(&[("shopping.size", "2")]).fixture("two flags");
    assert_eq!(length(&shorter), Some((26, 0)), "no byte is left over after the block");
    let longer = edited(&[("shopping.size", "6"), ("shopping.flag.5", "1")]).fixture("six flags, and the last one set");
    assert_eq!(length(&longer), Some((30, 0)));
    assert_eq!(value_at(&longer, "shopping.flag.5").as_deref(), Ok("1"));
    for save in [&shorter, &longer]
    {
        assert!(save.checksum_ok());
        assert_eq!(value_at(save, "shopping.flag.1").as_deref(), Ok("1"));
        assert_eq!(value_at(save, "shopping.price.1.price").as_deref(), Ok("750"));
        assert_eq!(save.payload(23), whole.payload(23), "the next block is as it was");
        assert_eq!(value_at(save, "stunt_jump.0.completed").as_deref(), Ok("true"));
    }
    let refused = edited(&[("shopping.size", "545")]).expect_err("more than the game keeps");
    assert!(refused.contains("at most 544"), "{refused}");
}

#[test]
fn a_count_that_does_not_make_room_is_refused()
{
    let mut save = edited(&[("car_generator.count", "3")]).fixture("room for three car generators");
    // The raw view of their number moves nothing: the third would be left over.
    let mut raw = |count: &str| {
        let edit = [("block.12.u32.0".to_string(), count.to_string())];
        return super::edit::apply_edits(&mut save, &edit).map_err(|error| return error.to_string());
    };
    let refused = raw("2").expect_err("a block of another length");
    assert!(refused.contains("block 12 (car generators) is 318 byte(s) long, and it is 352"), "{refused}");
    assert!(raw("3").is_ok(), "the same number changes nothing");
    let refused = edited(&[("shopping.count", "1")]).expect_err("the flags would be read as a price");
    assert!(refused.contains("could not be read any more after the edit, so nothing was written"), "{refused}");
}

#[test]
fn a_debt_is_shown_as_one()
{
    let save = edited(&[("player_info.money", "-500"), ("player_info.money_on_screen", "-500")]).fixture("a debt");
    assert_eq!(value_at(&save, "player_info.money_on_screen").as_deref(), Ok("-500"));
    let view = super::views::PlayerInfoView::read(&save).fixture("the player");
    assert_eq!((view.money, view.money_on_screen), (-500, -500));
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
