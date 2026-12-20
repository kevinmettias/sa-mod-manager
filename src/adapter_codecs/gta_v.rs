//! Test harness for the GTA V save codec now owned by the builtin-codecs crate.

use crate::prelude::*;
pub(crate) use sa_mod_manager_builtin_codecs::{HEADER_SIZE, PSIN_MAGIC, TITLE_END, title_checksum};

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32>
{
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    return Some(u32::from_be_bytes(slice.try_into().ok()?));
}

#[cfg(test)]
mod tests;
