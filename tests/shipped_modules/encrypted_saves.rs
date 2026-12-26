//! GTA V saves: a plain one is passed on, and an encrypted one needs the key in
//! the game's executable.

use crate::install::{Install, put, shipped_codec};
use sa_mod_manager_gta_v_codec::{HEADER_SIZE, PSIN_MAGIC, TITLE_END, title_checksum};

#[test]
fn a_plain_save_is_passed_on_and_an_encrypted_one_needs_the_executable()
{
    let install = Install::new("gta-v-save");
    let codec = shipped_codec("gta-v.save");
    let mut plain = vec![0u8; HEADER_SIZE.saturating_add(16)];
    put(&mut plain, 0, &1u32.to_be_bytes());
    let header = plain.get(..HEADER_SIZE).expect("the save holds its header");
    let checksum = title_checksum(header).expect("checksum");
    put(&mut plain, TITLE_END, &checksum.to_be_bytes());
    put(&mut plain, HEADER_SIZE, PSIN_MAGIC);

    let answer = sa_mod_manager_plugin_host::decrypt_save(&codec, install.root(), &plain)
        .expect("the module runs")
        .expect("a save");

    // The codec adds its progress table after the save itself.
    assert!(answer.starts_with(&plain));
    let mut encrypted = plain;
    put(&mut encrypted, HEADER_SIZE, &[0u8; 4]);
    let error = sa_mod_manager_plugin_host::decrypt_save(&codec, install.root(), &encrypted)
        .expect_err("a missing executable is refused")
        .to_string();
    assert!(error.contains("sandbox") && error.contains("GTA5.exe"), "{error}");
}
