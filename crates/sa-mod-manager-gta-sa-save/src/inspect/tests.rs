//! Tests of reading a save's fields and checksum and of writing a verified derived save, built on the shared sample save.

use super::*;

/// Unwrap a fixture value or fail the test with the fixture context.
trait FixtureValue<Unwrapped>
{
    fn fixture(self, what: &str) -> Unwrapped;
}

impl<Unwrapped, Failure: std::fmt::Debug> FixtureValue<Unwrapped> for Result<Unwrapped, Failure>
{
    fn fixture(self, what: &str) -> Unwrapped
    {
        return match self
        {
            Ok(value) => value,
            Err(err) => panic!("{what}: {err:?}"),
        };
    }
}

impl<Unwrapped> FixtureValue<Unwrapped> for Option<Unwrapped>
{
    fn fixture(self, what: &str) -> Unwrapped
    {
        return match self
        {
            Some(value) => value,
            None => panic!("{what}"),
        };
    }
}

/// Fixture values: the save under judgment is what these name.
const SAMPLE_MONEY: i32 = 123_456;
const SAMPLE_POINTS: u16 = 41;
const EDITED_MONEY: i32 = 654_321;
const BROKEN_MONEY: i32 = 1_000;
const BROKEN_POINTS: u16 = 1;
const SAMPLE_SLOT: u8 = 2;
/// The name and money edits the fixture makes.
const EXPECTED_EDIT_CHANGES: usize = 2;

#[test]
fn edits_a_checksum_valid_save_into_a_verified_derived_file()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-save-edit-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("fixture");
    let source = root.join("GTASAsf2.b");
    let original = sample_save_bytes(SAMPLE_MONEY, SAMPLE_POINTS);
    fs::write(&source, &original).fixture("write save");

    let mut document = open_save_document(&source).fixture("open");
    assert_eq!(document.name(), "TEST");
    assert_eq!(document.money(), i64::from(SAMPLE_MONEY));
    assert_eq!(
        document.to_bytes(),
        original,
        "an unchanged document must round-trip byte for byte"
    );
    assert!(document.write_derived(&root.join("unchanged.b")).is_err());

    document.set_name("After the heist").fixture("name");
    document.set_money(i64::from(EDITED_MONEY)).fixture("money");
    let output = root.join("GTASAsf3.b");
    let report = document.write_derived(&output).fixture("write derived");
    assert_eq!(report.changes.len(), EXPECTED_EDIT_CHANGES);
    assert_eq!(
        fs::read(&source).fixture("source"),
        original,
        "the source save is never modified"
    );
    let derived = inspect_save_file(&output).fixture("inspect derived");
    assert!(derived.checksum_ok);
    assert_eq!(derived.save_name.as_deref(), Some("After the heist"));
    assert_eq!(derived.money, Some(i64::from(EDITED_MONEY)));
    assert_eq!(derived.completed, Some(sample_save_completed(SAMPLE_POINTS)));
    assert_ne!(report.source_sha256, report.output_sha256);

    // A second write to the same derived path refuses to clobber it.
    assert!(document.write_derived(&output).is_err());
    // Bounded field edits.
    assert!(document.set_name(&"x".repeat(SA_NAME_BYTES)).is_err());
    assert!(document.set_name("bad\nname").is_err());
    assert!(document.set_money(-1).is_err());
    assert!(document.set_money(SA_MONEY_MAX + 1).is_err());
    // The source can never be chosen as the output.
    let mut same = open_save_document(&source).fixture("reopen");
    same.set_name("Other").fixture("name");
    assert!(same.write_derived(&source).is_err());

    // Editing refuses a save whose fixed block-1 framing is wrong, even if
    // a marker scan could still find a later player-info candidate.
    let mut broken = sample_save_bytes(BROKEN_MONEY, BROKEN_POINTS);
    *broken.get_mut(BLOCK_1_MARKER).fixture("the block 1 marker") = b'X';
    rewrite_checksum(&mut broken);
    let broken_path = root.join("broken.b");
    fs::write(&broken_path, broken).fixture("broken save");
    let error = open_save_document(&broken_path).expect_err("bad framing");
    assert!(format!("{error}").contains("block 1 marker"), "{error}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn reads_money_percentage_and_checksum()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-save-inspect-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("fixture");
    let path = root.join("GTASAsf2.b");
    let sample_save_value = sample_save_bytes(SAMPLE_MONEY, SAMPLE_POINTS);
    fs::write(&path, sample_save_value).fixture("write save");
    let info = inspect_save_file(&path).fixture("inspect");
    assert!(info.checksum_ok);
    assert_eq!(info.slot, Some(SAMPLE_SLOT));
    assert_eq!(info.version, 1);
    assert_eq!(info.save_name.as_deref(), Some("TEST"));
    assert_eq!(info.money, Some(i64::from(SAMPLE_MONEY)));
    assert_eq!(info.completed, Some(sample_save_completed(SAMPLE_POINTS)));
    assert!(info.block_markers >= CANONICAL_BLOCK_COUNT);
    fs::remove_dir_all(&root).fixture("remove fixture");
}
