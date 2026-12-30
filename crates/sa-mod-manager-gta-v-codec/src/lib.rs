//! GTA V PC save codec: runtime key derivation from the user's executable,
//! AES-256-ECB body decryption and encryption, the plaintext title checksum, the
//! progress table read out of the decrypted body, the values that can be changed
//! in it, the world map drawn from the radar tiles, and the marks the game puts on it.

mod aes;
mod encode;
mod jooat;
mod progress;
mod pso;
mod title;
mod world_map;

use std::fmt;
use std::path::Path;
use std::sync::OnceLock;

use sha2::{Digest, Sha256};

pub use self::encode::{encrypt_save_with_key, was_encrypted};
use self::jooat::{jooat_digest, jooat_update};
pub use self::progress::TABLE_MARKER;
pub use self::title::{is_save_name, written_at};
use self::progress::append_progress_table;
pub use self::world_map::{DRAWING_ARCHIVE, ArchiveScan, BlockForm, BuiltWorld, TextureAt, best_texture_name, best_texture_name_for, best_texture_for, mesh_texture_names_for, scan_archive, Drawable, build_world, best_texture, packed_texture, shape_of, DrawableCorner, DrawableMesh, DrawablePlace, drawable_in_resource, read_archive_drawable_places, read_dictionary_drawable_places, textures_in_dictionary_at, MAP_ARCHIVE, MapIcon, MapImage, Placement, read_archive_drawables, read_dictionary_drawables, read_drawable, read_drawable_at, WorldTexture, read_archive_texture_names, read_archive_textures, read_map_drawing, read_map_icons, read_map_image, read_placements, read_roads, read_texture_dictionary};

/// The number a model is placed with: the one-at-a-time hash of its name in small letters,
/// without the `.#dr` or `.#dd` ending of the file.
#[must_use]
pub fn model_hash(name: &str) -> u32
{
    return self::jooat::stat_hash(name);
}

pub const HEADER_SIZE: usize = 0x108;
pub const TITLE_END: usize = 0x104;
pub const PSIN_MAGIC: &[u8; 4] = b"PSIN";
const EXECUTABLE_NAMES: [&str; 2] = ["GTA5.exe", "GTA5_Enhanced.exe"];
pub const KEY_FINGERPRINT: [u8; 32] = [
    0x44, 0x13, 0x24, 0xbf, 0x64, 0xf6, 0x70, 0x49,
    0xbd, 0x09, 0xa9, 0x53, 0xf2, 0x78, 0x7b, 0x07,
    0x97, 0xc7, 0xdd, 0xe2, 0x79, 0x3b, 0x3d, 0xaf,
    0xe0, 0xc2, 0xb8, 0x43, 0x83, 0xee, 0x2f, 0x13,
];

/// A GTA V save codec failure with a user-readable reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodecError(String);

impl fmt::Display for CodecError
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(&self.0);
    }
}

impl std::error::Error for CodecError {}

impl CodecError
{
    fn usage(message: String) -> Self
    {
        return Self(message);
    }
}

pub struct GtaVCodecs
{
    key: OnceLock<Option<[u8; 32]>>,
}

impl Default for GtaVCodecs
{
    fn default() -> Self
    {
        return Self::new();
    }
}

impl GtaVCodecs
{
    pub fn new() -> Self
    {
        return Self { key: OnceLock::new() };
    }

    /// Decrypt a GTA V PC save body using a key found in the user's own game
    /// executable, returning the full save with the body in plaintext and the
    /// progress table after it.
    pub fn decrypt_save(
        &self,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Vec<u8>, CodecError>
    {
        let key = if is_encrypted(bytes)? { self.save_key(install_root)? } else { [0u8; 32] };
        return decrypt_save_with_key(bytes, &key);
    }

    /// Encode what [`Self::decrypt_save`] returned as a save file again, with the
    /// values its table holds now.
    pub fn encrypt_save(
        &self,
        install_root: &Path,
        decoded: &[u8],
    ) -> Result<Vec<u8>, CodecError>
    {
        let key = if was_encrypted(decoded)? { self.save_key(install_root)? } else { [0u8; 32] };
        return encrypt_save_with_key(decoded, &key);
    }

    fn save_key(&self, install_root: &Path) -> Result<[u8; 32], CodecError>
    {
        let key = match self.key.get()
        {
            Some(Some(key)) => *key,
            _ => derive_save_key(install_root)?,
        };
        let _ = self.key.set(Some(key));
        return Ok(key);
    }
}

/// Decrypt a GTA V PC save body with a caller-supplied runtime key, returning
/// the full save with the body in plaintext and the progress table after it.
pub fn decrypt_save_with_key(bytes: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, CodecError>
{
    if !is_encrypted(bytes)?
    {
        return Ok(append_progress_table(bytes.to_vec(), false));
    }
    return decrypt_with_key(bytes, key).map(|save| return append_progress_table(save, true));
}

/// Whether a save file needs the key of its game to be read.
///
/// # Errors
///
/// When the file is no whole save, so that no key would help.
pub fn is_encrypted(bytes: &[u8]) -> Result<bool, CodecError>
{
    return Ok(validated_save_body(bytes)?.get(..4) != Some(PSIN_MAGIC.as_slice()));
}

fn validated_save_body(bytes: &[u8]) -> Result<&[u8], CodecError>
{
    let header = bytes.get(..HEADER_SIZE).ok_or_else(|| {
        CodecError::usage(format!(
            "this save of GTA V was cut off or is damaged: it has {} bytes, and its title alone takes {HEADER_SIZE}",
            bytes.len()
        ))
    })?;
    let stored = read_u32_be(header, TITLE_END)
        .ok_or_else(|| CodecError::usage("GTA V save header is truncated".to_string()))?;
    let computed = title_checksum(header)
        .ok_or_else(|| CodecError::usage("GTA V save title cannot be read".to_string()))?;
    if stored != computed
    {
        return Err(CodecError::usage(format!(
            "this save of GTA V is damaged: the checksum of its title is {stored:#010x} and should be {computed:#010x}"
        )));
    }
    let body = bytes.get(HEADER_SIZE..).ok_or_else(|| {
        CodecError::usage("GTA V save body is missing".to_string())
    })?;
    if body.len().rem_euclid(16) != 0
    {
        return Err(CodecError::usage(format!(
            "this save of GTA V was cut off or is damaged: {} bytes follow its title, and they come in sixteens",
            body.len()
        )));
    }
    return Ok(body);
}

fn decrypt_with_key(bytes: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, CodecError>
{
    let round_keys = aes::expand_key(key);
    let mut output = bytes.to_vec();
    map_body_blocks(&mut output, |block| return aes::decrypt_block(&round_keys, block))?;
    if output.get(HEADER_SIZE..HEADER_SIZE.saturating_add(4)) != Some(PSIN_MAGIC.as_slice())
    {
        return Err(CodecError::usage(
            "this save of GTA V cannot be decrypted: it is damaged, or another version of the game wrote it"
                .to_string(),
        ));
    }
    return Ok(output);
}

/// Replace every 16-byte block of the body; the header stays as it is.
fn map_body_blocks(
    save: &mut [u8],
    cipher: impl Fn([u8; 16]) -> [u8; 16],
) -> Result<(), CodecError>
{
    let body = save.get_mut(HEADER_SIZE..).unwrap_or(&mut []);
    for chunk in body.chunks_exact_mut(16)
    {
        let block = <[u8; 16]>::try_from(&*chunk)
            .map_err(|_| CodecError::usage("AES block conversion failed".to_string()))?;
        chunk.copy_from_slice(&cipher(block));
    }
    return Ok(());
}

pub fn title_checksum(header: &[u8]) -> Option<u32>
{
    let iv = header.get(0..4)?;
    let title = header.get(4..TITLE_END)?;
    let reversed = [iv.get(3).copied()?, iv.get(2).copied()?, iv.get(1).copied()?, iv.get(0).copied()?];
    let mut state = jooat_update(0, &reversed);
    state = jooat_digest(state);
    state = jooat_update(state, title);
    state = jooat_digest(state);
    return Some(state);
}

fn derive_save_key(install_root: &Path) -> Result<[u8; 32], CodecError>
{
    for name in EXECUTABLE_NAMES
    {
        let path = install_root.join(name);
        if path.is_file()
        {
            return find_key_in_executable(&path);
        }
    }
    return Err(CodecError::usage(format!(
        "GTA V executable not found ({} expected under {})",
        EXECUTABLE_NAMES.join(" or "),
        install_root.display()
    )));
}

fn find_key_in_executable(path: &Path) -> Result<[u8; 32], CodecError>
{
    let bytes = std::fs::read(path)
        .map_err(|err| CodecError::usage(format!("read GTA V executable {}: {err}", path.display())))?;
    let (start, end) = data_section_range(&bytes)
        .unwrap_or((0, bytes.len()));
    let data = bytes.get(start..end).ok_or_else(|| {
        CodecError::usage(format!("GTA V executable {} has an invalid data section", path.display()))
    })?;
    for step in [4usize, 1usize]
    {
        let mut offset = 0usize;
        while offset.saturating_add(32) <= data.len()
        {
            let Some(candidate) = data.get(offset..offset.saturating_add(32)) else
            {
                break;
            };
            if Sha256::digest(candidate).as_slice() == KEY_FINGERPRINT
            {
                let mut key = [0u8; 32];
                key.copy_from_slice(candidate);
                return Ok(key);
            }
            offset = offset.saturating_add(step);
        }
    }
    return Err(CodecError::usage(format!(
        "GTA V save key fingerprint was not found in {}; the executable version may be unsupported",
        path.display()
    )));
}

fn data_section_range(bytes: &[u8]) -> Option<(usize, usize)>
{
    let pe_value = read_u32_le(bytes, 0x3c)?;
    let pe_offset = usize::try_from(pe_value).ok()?;
    if bytes.get(pe_offset..pe_offset.checked_add(4)?) != Some(b"PE\0\0".as_slice())
    {
        return None;
    }
    let coff = pe_offset.checked_add(4)?;
    let section_count = read_u16_le(bytes, coff.checked_add(2)?)?;
    let sections = usize::from(section_count);
    let optional_value = read_u16_le(bytes, coff.checked_add(16)?)?;
    let optional_size = usize::from(optional_value);
    let table = coff.checked_add(20)?.checked_add(optional_size)?;
    for index in 0..sections
    {
        let header = table.checked_add(index.checked_mul(40)?)?;
        let name = bytes.get(header..header.checked_add(8)?)?;
        let trimmed = name.split(|byte| *byte == 0).next().unwrap_or(&[]);
        if trimmed != b".data"
        {
            continue;
        }
        let size_value = read_u32_le(bytes, header.checked_add(16)?)?;
        let size = usize::try_from(size_value).ok()?;
        let pointer_value = read_u32_le(bytes, header.checked_add(20)?)?;
        let pointer = usize::try_from(pointer_value).ok()?;
        let end = pointer.checked_add(size)?;
        if end <= bytes.len()
        {
            return Some((pointer, end));
        }
    }
    return None;
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32>
{
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    return Some(u32::from_be_bytes(slice.try_into().ok()?));
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Option<u16>
{
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    return Some(u16::from_be_bytes(slice.try_into().ok()?));
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32>
{
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    return Some(u32::from_le_bytes(slice.try_into().ok()?));
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16>
{
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    return Some(u16::from_le_bytes(slice.try_into().ok()?));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    #[test]
    fn decrypt_save_with_key_recovers_a_plaintext_psin_body()
    {
        let mut header = vec![0u8; HEADER_SIZE];
        header[..4].copy_from_slice(&1u32.to_be_bytes());
        let checksum = title_checksum(&header).expect("checksum");
        let checksum_offset = TITLE_END;
        header[checksum_offset..checksum_offset + 4].copy_from_slice(&checksum.to_be_bytes());
        let mut plain = header.clone();
        plain.extend_from_slice(b"PSIN0123456789ab");
        let mut key = [0u8; 32];
        for (index, slot) in key.iter_mut().enumerate()
        {
            *slot = u8::try_from(index).expect("index fits");
        }
        let round_keys = aes::expand_key(&key);
        let block = *b"PSIN0123456789ab";
        let cipher = aes::encrypt_block(&round_keys, block);
        let mut encrypted = header;
        encrypted.extend_from_slice(&cipher);
        let decrypted = decrypt_save_with_key(&encrypted, &key).expect("decrypts");
        assert_eq!(decrypted.get(..plain.len()), Some(plain.as_slice()));
        assert_eq!(
            decrypted.get(plain.len()..plain.len() + TABLE_MARKER.len()),
            Some(TABLE_MARKER.as_slice())
        );
    }

    #[test]
    fn a_save_that_cannot_be_decrypted_is_told_as_damaged()
    {
        let key = [7u8; 32];
        let mut save = vec![0u8; HEADER_SIZE + 32];
        let checksum = title_checksum(&save).expect("checksum");
        save[TITLE_END..TITLE_END + 4].copy_from_slice(&checksum.to_be_bytes());
        let told = |save: &[u8]| return decrypt_save_with_key(save, &key).expect_err("no save").to_string();

        assert!(told(&save).contains("cannot be decrypted: it is damaged"), "{}", told(&save));
        assert!(told(&save[..HEADER_SIZE + 20]).contains("cut off or is damaged: 20 bytes"));
        assert!(told(&save[..100]).contains("cut off or is damaged: it has 100 bytes"));
        save[TITLE_END] ^= 1;
        assert!(told(&save).contains("is damaged: the checksum of its title"));
    }
}
