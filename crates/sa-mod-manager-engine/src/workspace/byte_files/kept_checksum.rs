//! A save whose bytes were changed keeps a checksum that fits them: a game does not load one that has
//! another. It is one more change to the open file, so it is seen and undone like the others.

use crate::capabilities::save_layout::annotated::Endian;
use crate::prelude::AppError;
use super::{ByteFile, HeldBytes, save_fields};

impl ByteFile
{
    /// Set the checksum of a save to what its changed bytes need. Left alone when it did not fit before,
    /// or was changed by hand. Returns whether it was set.
    pub fn mend_checksum(&mut self) -> Result<bool, AppError>
    {
        let HeldBytes::Memory(original) = self.document.original() else
        {
            return Ok(false);
        };
        let checksum_of = |bytes: &[u8]| return save_fields(&self.path, bytes).and_then(|fields| return Some((fields.endian, fields.checksum?)));
        let Some((endian, now)) = checksum_of(&self.content()?).filter(|(_, now)| return !now.verified) else
        {
            return Ok(false);
        };
        let before = checksum_of(self.written.as_ref().unwrap_or(original));
        if !before.is_some_and(|(_, before)| return before.verified && before.stored == now.stored)
        {
            return Ok(false);
        }
        let bytes = match endian
        {
            Endian::Little => now.recomputed.to_le_bytes(),
            Endian::Big => now.recomputed.to_be_bytes(),
        };
        let at = u64::try_from(now.store.from).map_err(|err| return AppError::Tool(err.to_string()))?;
        self.document.replace("Checksum", at..at.saturating_add(4), &bytes).map_err(AppError::Usage)?;
        return Ok(true);
    }
}
