//! Replacing an entry in a VER2 IMG archive and writing the derived archive.

use std::fs;
use super::*;

/// A VER2 IMG sector and the width of its entry-name field.
const IMG_SECTOR_BYTES: usize = 2048;
const IMG_NAME_BYTES: usize = 24;

/// A derived archive written to a bare file name lands in the working folder.
/// `Path::parent` of `out.img` is the empty path, which is no directory, so
/// the command refused with "derived IMG output directory does not exist: ".
#[test]
fn an_img_entry_replaced_into_a_bare_file_name_lands_in_the_working_folder()
{
    let root = temp_root("img-bare-output");
    let sector = [0u8; IMG_SECTOR_BYTES];
    let mut archive = Vec::new();
    archive.extend_from_slice(b"VER2");
    archive.extend_from_slice(&1u32.to_le_bytes());
    archive.extend_from_slice(&1u32.to_le_bytes());
    archive.extend_from_slice(&1u16.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    let mut name = [0u8; IMG_NAME_BYTES];
    name.get_mut(..b"infernus.dff".len())
        .expect("the entry name fits the name field")
        .copy_from_slice(b"infernus.dff");
    archive.extend_from_slice(&name);
    archive.resize(IMG_SECTOR_BYTES, 0);
    archive.extend_from_slice(&sector);
    fs::write(root.join("source.img"), &archive).expect("write archive");
    fs::write(root.join("new.dff"), b"model").expect("write payload");

    run(
        &root,
        &["asset", "replace", "source.img", "infernus.dff", "--payload", "new.dff", "--output", "out.img"],
    );

    assert!(root.join("out.img").is_file(), "the derived archive is written beside the source");
    run(&root, &["asset", "verify", "out.img"]);
    fs::remove_dir_all(&root).expect("remove fixture");
}
