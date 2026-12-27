//! The GTA V save codec, as the package's module runs it.

use crate::prelude::*;
use crate::adapter_codecs::CodecSet;
use sa_mod_manager_gta_v_codec::{HEADER_SIZE, PSIN_MAGIC, TITLE_END, title_checksum};

#[test]
fn gta_v_title_checksum_matches_a_literal_header()
{
    let mut header = vec![0u8; HEADER_SIZE];
    write_test(&mut header, 0, &1u32.to_be_bytes());
    let title = "Target Practice (20.5%) - 12/12/26 00:27:47";
    let mut offset = 4usize;
    for unit in title.encode_utf16()
    {
        write_test(&mut header, offset, &unit.to_le_bytes());
        offset = offset.saturating_add(2);
    }
    let checksum = title_checksum(&header).expect("checksum");
    assert_eq!(checksum, 0x1bf8_8dd6);
    write_test(&mut header, TITLE_END, &checksum.to_be_bytes());
    let stored = read_u32_be(&header, TITLE_END).expect("stored");
    assert_eq!(stored, title_checksum(&header).expect("recomputed"));
}

#[test]
fn gta_v_decrypts_real_saves_when_requested()
{
    let Some(folder) = env::var_os("SA_MOD_MANAGER_REAL_GTA_V_SAVES") else
    {
        eprintln!("gta_v codec: skipped (SA_MOD_MANAGER_REAL_GTA_V_SAVES is not set)");
        return;
    };
    let Some(root) = env::var_os("SA_MOD_MANAGER_REAL_GTA_V_ROOT") else
    {
        eprintln!("gta_v codec: skipped (SA_MOD_MANAGER_REAL_GTA_V_ROOT is not set)");
        return;
    };
    let root = PathBuf::from(root);
    let entries = fs::read_dir(PathBuf::from(folder)).expect("read GTA V save folder");
    let codecs = CodecSet::of_bundled("gta-v");
    let mut checked = 0usize;
    for entry in entries.flatten()
    {
        let path = entry.path();
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        if !path.is_file() || !name.starts_with("SGTA5") || name.ends_with(".bak")
        {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else
        {
            continue;
        };
        if bytes.len() < HEADER_SIZE || bytes.get(..4) != Some([0, 0, 0, 1].as_slice())
        {
            continue;
        }
        let decrypted = codecs
            .decrypt_save("gta-v.save", &root, &bytes)
            .unwrap_or_else(|err| panic!("decrypt {}: {err}", path.display()))
            .expect("known gta-v.save codec");
        assert_eq!(
            decrypted.get(HEADER_SIZE..HEADER_SIZE.saturating_add(4)),
            Some(PSIN_MAGIC.as_slice()),
            "{}",
            path.display()
        );
        checked = checked.saturating_add(1);
    }
    assert!(checked > 0, "no GTA V saves checked");
    println!("gta_v codec: decrypted {checked} real save(s)");
}

fn write_test(bytes: &mut [u8], offset: usize, data: &[u8])
{
    let end = offset.checked_add(data.len()).expect("range end fits");
    bytes
        .get_mut(offset..end)
        .expect("test buffer range")
        .copy_from_slice(data);
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32>
{
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    return Some(u32::from_be_bytes(slice.try_into().ok()?));
}
