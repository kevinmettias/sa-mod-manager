//! GTA V saves: a plain one is read and written without a key, and an encrypted
//! one needs the key in the game's executable for both.

use crate::install::{Install, put, shipped_codec};
use sa_mod_manager_gta_v_codec::{HEADER_SIZE, PSIN_MAGIC, TITLE_END, title_checksum};
use sa_mod_manager_plugin_host::{decrypt_save, encrypt_save};

/// Starts the table the codec adds after the save. `packages/gta-v/save-layout.toml`
/// names it as well.
const TABLE_MARKER: &[u8] = b"GTA-V-PROGRESS-3";
/// The checksum the codec worked out, counted from the end of the marker.
const COMPUTED_CHECKSUM: usize = 0x0c;
/// 1 for a save whose file is encrypted.
const ENCRYPTED_FLAG: usize = 0x2c;
/// Michael's cash, the first of the values that can be changed.
const FIRST_VALUE: usize = 0x2c80;

/// A plain save whose container holds nothing. Its checksum is not set.
fn empty_save() -> Vec<u8>
{
    let chunk = |magic: &[u8; 4], contents: &[u8]| {
        let length = u32::try_from(contents.len().saturating_add(8)).expect("a small chunk");
        return [magic.as_slice(), &length.to_be_bytes(), contents].concat();
    };
    let mut save = vec![0u8; HEADER_SIZE];
    put(&mut save, 0, &1u32.to_be_bytes());
    let checksum = title_checksum(&save).expect("the header holds a title");
    put(&mut save, TITLE_END, &checksum.to_be_bytes());
    // Eight bytes of data make the body whole blocks of the cipher.
    save.extend(chunk(PSIN_MAGIC, &[0u8; 8]));
    save.extend(chunk(b"PMAP", &[0u8; 8]));
    save.extend(chunk(b"PSCH", &[0u8; 4]));
    save.extend(chunk(b"CHKS", &[0u8; 12]));
    return save;
}

/// Where the table's numbers begin in a decoded save.
fn table_start(save: &[u8]) -> usize
{
    return save.len().saturating_add(TABLE_MARKER.len());
}

#[test]
fn a_plain_save_is_passed_on_and_an_encrypted_one_needs_the_executable()
{
    let install = Install::new("gta-v-save");
    let codec = shipped_codec("gta-v.save");
    let plain = empty_save();

    let answer = decrypt_save(&codec, install.root(), &plain)
        .expect("the module runs")
        .expect("a save");

    // The codec adds its progress table after the save itself.
    assert!(answer.starts_with(&[plain.as_slice(), TABLE_MARKER].concat()));
    let mut encrypted = plain;
    put(&mut encrypted, HEADER_SIZE, &[0u8; 4]);
    let error = decrypt_save(&codec, install.root(), &encrypted)
        .expect_err("a missing executable is refused")
        .to_string();
    assert!(error.contains("sandbox") && error.contains("GTA5.exe"), "{error}");
}

#[test]
fn a_plain_save_is_written_back_and_a_damaged_or_changed_one_is_refused()
{
    let install = Install::new("gta-v-write");
    let codec = shipped_codec("gta-v.save");
    let mut save = empty_save();
    let decode = |save: &[u8]| {
        return decrypt_save(&codec, install.root(), save)
            .expect("the module runs")
            .expect("a save");
    };
    let refusal = |decoded: &[u8]| {
        return encrypt_save(&codec, install.root(), decoded)
            .expect_err("the module refuses to write it")
            .to_string();
    };

    // The empty container's checksum is still missing, so the save is damaged.
    let damaged = decode(&save);
    let error = refusal(&damaged);
    assert!(error.contains("checksum does not match"), "{error}");

    let table = table_start(&save);
    let computed_at = table.saturating_add(COMPUTED_CHECKSUM);
    let computed = damaged
        .get(computed_at..computed_at.saturating_add(4))
        .expect("the table holds the checksum");
    let checksum_at = save.len().saturating_sub(8);
    put(&mut save, checksum_at, computed);
    let decoded = decode(&save);
    let written = encrypt_save(&codec, install.root(), &decoded).expect("the module runs");
    assert_eq!(written.as_deref(), Some(save.as_slice()), "unchanged, byte for byte");

    // A value this save has no place for, and one of the numbers only shown.
    for at in [FIRST_VALUE, 0x10]
    {
        let mut changed = decoded.clone();
        put(&mut changed, table.saturating_add(at), &7u32.to_be_bytes());
        refusal(&changed);
    }

    let mut from_encrypted = decoded;
    put(&mut from_encrypted, table.saturating_add(ENCRYPTED_FLAG), &1u32.to_be_bytes());
    let error = refusal(&from_encrypted);
    assert!(error.contains("sandbox") && error.contains("GTA5.exe"), "{error}");
}
