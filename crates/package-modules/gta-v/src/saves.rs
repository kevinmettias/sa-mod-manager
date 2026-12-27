//! The `decrypt_save` and `encrypt_save` operations: a save in plain bytes and
//! back, with the key read from the player's own executable. And `save_recency`:
//! which save the player made last.

use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{
    contained_file_size, contained_find_sha256_window, read_contained_range, read_range_exact,
};
use sa_mod_manager_wasm_codec_guest::request::{decode_hex, encode_hex, required_text, text};
use serde_json::{Value, json};

const HEADER_BYTES: usize = 0x4000;

/// The title of a save tells when the game wrote it, which its file date does
/// not once the Rockstar launcher has synced it.
pub(crate) fn save_recency(request: &Value) -> Value
{
    let name = text(request, "name");
    let is_save = sa_mod_manager_gta_v_codec::is_save_name(name);
    let path = request.get("path").and_then(Value::as_str).filter(|_| return is_save);
    let header = path.and_then(|path| return read_contained_range(path, 0, sa_mod_manager_gta_v_codec::HEADER_SIZE));
    let key = header.and_then(|header| return sa_mod_manager_gta_v_codec::written_at(&header));
    return json!({
        "is_save_name": is_save,
        "key": key.map(|(day, time)| return json!([day, time])),
    });
}

pub(crate) fn decrypt_save(request: &Value) -> Value
{
    return json!({ "bytes_hex": encode_hex(&decrypt(&request_bytes(request))) });
}

/// The reverse, for a decoded save whose values may have been changed.
pub(crate) fn encrypt_save(request: &Value) -> Value
{
    return json!({ "bytes_hex": encode_hex(&encrypt(&request_bytes(request))) });
}

fn request_bytes(request: &Value) -> Vec<u8>
{
    return decode_hex(required_text(request, "bytes_hex"))
        .unwrap_or_else(|| refuse("`bytes_hex` is not hexadecimal"));
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16>
{
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 2] = slice.try_into().ok()?;
    return Some(u16::from_le_bytes(array));
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 4] = slice.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}

fn data_section_range(executable: &str, file_len: u64) -> Option<(u64, u64)>
{
    let header_len = usize::try_from(
        file_len.min(u64::try_from(HEADER_BYTES).unwrap_or(0)),
    )
    .ok()?;
    let bytes = read_range_exact(executable, 0, header_len)?;
    let pe_value = read_u32(&bytes, 0x3c)?;
    let pe_offset = usize::try_from(pe_value).ok()?;
    let signature_end = pe_offset.checked_add(4)?;
    if bytes.get(pe_offset..signature_end) != Some(b"PE\0\0".as_slice())
    {
        return None;
    }
    let coff = signature_end;
    let section_count = usize::from(read_u16(&bytes, coff.checked_add(2)?)?);
    let optional_size = usize::from(read_u16(&bytes, coff.checked_add(16)?)?);
    let table = coff.checked_add(20)?.checked_add(optional_size)?;
    for index in 0..section_count
    {
        let header = table.checked_add(index.checked_mul(40)?)?;
        let name_end = header.checked_add(8)?;
        let name = bytes.get(header..name_end)?;
        let trimmed = name.split(|byte| *byte == 0).next().unwrap_or(&[]);
        if trimmed != b".data"
        {
            continue;
        }
        let size = u64::from(read_u32(&bytes, header.checked_add(16)?)?);
        let pointer = u64::from(read_u32(&bytes, header.checked_add(20)?)?);
        let end = pointer.checked_add(size)?;
        if end <= file_len
        {
            return Some((pointer, end));
        }
    }
    return None;
}

fn derive_key() -> [u8; 32]
{
    for name in ["GTA5.exe", "GTA5_Enhanced.exe"]
    {
        let Some(file_len) = contained_file_size(name) else
        {
            continue;
        };
        let (start, end) = data_section_range(name, file_len)
            .unwrap_or((0, file_len));
        for step in [4i32, 1i32]
        {
            let Some(offset) = contained_find_sha256_window(
                name,
                start,
                end,
                &sa_mod_manager_gta_v_codec::KEY_FINGERPRINT,
                step,
            ) else
            {
                continue;
            };
            let key_bytes = read_range_exact(
                name,
                offset,
                sa_mod_manager_gta_v_codec::KEY_FINGERPRINT.len(),
            )
            .unwrap_or_else(|| refuse(format!("cannot read the save key from `{name}`")));
            let Ok(key) = <[u8; 32]>::try_from(key_bytes.as_slice()) else
            {
                refuse("the save key has an unexpected length");
            };
            return key;
        }
    }
    refuse("the save key was not found in GTA5.exe or GTA5_Enhanced.exe in the game folder");
}

fn decrypt(bytes: &[u8]) -> Vec<u8>
{
    let header_size = sa_mod_manager_gta_v_codec::HEADER_SIZE;
    let magic_end = header_size.saturating_add(sa_mod_manager_gta_v_codec::PSIN_MAGIC.len());
    let already_plain = bytes
        .get(header_size..magic_end)
        == Some(sa_mod_manager_gta_v_codec::PSIN_MAGIC.as_slice());
    let key = if already_plain
    {
        [0u8; 32]
    }
    else
    {
        derive_key()
    };
    return sa_mod_manager_gta_v_codec::decrypt_save_with_key(bytes, &key)
        .unwrap_or_else(|reason| refuse(reason));
}

fn encrypt(decoded: &[u8]) -> Vec<u8>
{
    let encrypted = sa_mod_manager_gta_v_codec::was_encrypted(decoded)
        .unwrap_or_else(|reason| refuse(reason));
    let key = if encrypted { derive_key() } else { [0u8; 32] };
    return sa_mod_manager_gta_v_codec::encrypt_save_with_key(decoded, &key)
        .unwrap_or_else(|reason| refuse(reason));
}
