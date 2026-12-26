//! The archive cipher: AES-256 in ECB mode, applied sixteen times over.
//!
//! The key is found at run time in the owner's own executable by its
//! fingerprint; it is never stored here.

use std::ops::Range;

use aes::{Aes256, Block};
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecrypt, KeyInit};

use crate::{CodecError, FileSource, read_u16, read_u32};

const BLOCK_BYTES: usize = 16;
pub(crate) const PASSES: usize = 16;
const KEY_BYTES: usize = 32;
/// The key starts on a four-byte boundary in the executable measured.
const KEY_ALIGNMENT: u32 = 4;
const EXECUTABLE_HEADER_BYTES: u64 = 4096;
const SECTION_HEADER_BYTES: usize = 40;

/// SHA-256 of the 32-byte archive key.
const KEY_FINGERPRINT: [u8; 32] = [
    0x41, 0xc7, 0x2c, 0xe6, 0xf1, 0x12, 0xa2, 0x78,
    0xb8, 0x9f, 0x42, 0xcd, 0x34, 0xfb, 0x9d, 0xe3,
    0x80, 0x74, 0xde, 0x03, 0xcd, 0xa8, 0x9d, 0x36,
    0x7c, 0xef, 0x38, 0x1d, 0x08, 0x7a, 0x27, 0xec,
];

/// Decrypts archive tables and script bodies.
pub struct ArchiveCipher
{
    cipher: Aes256,
}

impl ArchiveCipher
{
    #[must_use]
    pub fn from_key(key: &[u8; KEY_BYTES]) -> Self
    {
        return Self { cipher: Aes256::new(GenericArray::from_slice(key)) };
    }

    /// Find the key in the owner's executable.
    pub fn from_executable<S: FileSource>(
        source: &S,
        executable: &str,
    ) -> Result<Self, CodecError>
    {
        return Self::from_executable_with(source, executable, &KEY_FINGERPRINT);
    }

    pub(crate) fn from_executable_with<S: FileSource>(
        source: &S,
        executable: &str,
        fingerprint: &[u8; 32],
    ) -> Result<Self, CodecError>
    {
        let file_len = source.file_len(executable)?.ok_or_else(|| {
            return CodecError::new(format!(
                "`{executable}` is missing, so the archive key cannot be read from it"
            ));
        })?;
        let mut ranges = Vec::with_capacity(2);
        if let Some(range) = data_section_range(source, executable, file_len)?
        {
            ranges.push(range);
        }
        ranges.push(0..file_len);
        for range in ranges
        {
            let found =
                source.find_sha256_window(executable, range, fingerprint, KEY_ALIGNMENT)?;
            let Some(offset) = found else
            {
                continue;
            };
            let bytes = source.read_range(executable, offset, KEY_BYTES)?;
            let key = <[u8; KEY_BYTES]>::try_from(bytes.as_slice())
                .map_err(|_| CodecError::new(format!("read the archive key from `{executable}`")))?;
            return Ok(Self::from_key(&key));
        }
        return Err(CodecError::new(format!(
            "`{executable}` does not hold the known archive key"
        )));
    }

    /// Decrypt the whole 16-byte blocks of `bytes`. A shorter tail is stored
    /// unencrypted and stays as it is.
    pub fn decrypt(&self, bytes: &mut [u8])
    {
        let mut blocks: Vec<Block> = bytes
            .chunks_exact(BLOCK_BYTES)
            .map(Block::clone_from_slice)
            .collect();
        for _ in 0..PASSES
        {
            self.cipher.decrypt_blocks(&mut blocks);
        }
        for (chunk, block) in bytes.chunks_exact_mut(BLOCK_BYTES).zip(&blocks)
        {
            chunk.copy_from_slice(block);
        }
    }
}

/// The file range of the executable's `.data` section, where the key lies.
fn data_section_range<S: FileSource>(
    source: &S,
    executable: &str,
    file_len: u64,
) -> Result<Option<Range<u64>>, CodecError>
{
    let length = usize::try_from(file_len.min(EXECUTABLE_HEADER_BYTES)).unwrap_or(0);
    let header = source.read_range(executable, 0, length)?;
    return Ok(data_section(&header)
        .filter(|range| range.start < range.end && range.end <= file_len));
}

fn data_section(header: &[u8]) -> Option<Range<u64>>
{
    let signature = usize::try_from(read_u32(header, 0x3c)?).ok()?;
    if header.get(signature..signature.checked_add(4)?)? != b"PE\0\0".as_slice()
    {
        return None;
    }
    let section_count = usize::from(read_u16(header, signature.checked_add(6)?)?);
    let optional_bytes = usize::from(read_u16(header, signature.checked_add(20)?)?);
    let sections = signature.checked_add(24)?.checked_add(optional_bytes)?;
    for section in header
        .get(sections..)?
        .chunks_exact(SECTION_HEADER_BYTES)
        .take(section_count)
    {
        if section.get(..6) == Some(b".data\0".as_slice())
        {
            let start = u64::from(read_u32(section, 20)?);
            let end = start.checked_add(u64::from(read_u32(section, 16)?))?;
            return Some(start..end);
        }
    }
    return None;
}
