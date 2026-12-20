//! GTA V PC save codec wrapper around the game-owned codec crate.

pub(crate) use sa_mod_manager_gta_v_codec::{HEADER_SIZE, PSIN_MAGIC, TITLE_END, title_checksum};

use crate::prelude::*;

pub(crate) struct GtaVCodecs
{
    inner: sa_mod_manager_gta_v_codec::GtaVCodecs,
}

impl GtaVCodecs
{
    pub(crate) fn new() -> Self
    {
        return Self {
            inner: sa_mod_manager_gta_v_codec::GtaVCodecs::new(),
        };
    }

    /// Decrypt a GTA V PC save body using a key found in the user's own game
    /// executable, returning the full save with the body in plaintext.
    pub(crate) fn decrypt_save(
        &self,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Vec<u8>, AppError>
    {
        return self
            .inner
            .decrypt_save(install_root, bytes)
            .map_err(|err| AppError::Usage(err.to_string()));
    }
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32>
{
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    return Some(u32::from_be_bytes(slice.try_into().ok()?));
}

#[cfg(test)]
mod tests;
