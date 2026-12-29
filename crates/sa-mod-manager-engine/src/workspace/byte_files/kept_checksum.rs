//! A save whose bytes were changed keeps a checksum that fits them: a game does not load one that has
//! another. It is one more change to the open file, so it is seen and undone like the others.

use crate::capabilities::save_layout::annotated::Endian;
use crate::prelude::AppError;
use sa_mod_manager_byte_editing::checksum_rule::{ChecksumRule, find_rules};
use sa_mod_manager_byte_editing::source::ByteSource;
use super::{ByteFile, HeldBytes, save_fields};

impl ByteFile
{
    /// Have the checksum of a file kept right whose rule is known, as that of a save is whose layout a package has.
    pub fn keep_checksum(&mut self, rule: ChecksumRule) -> Result<(), AppError>
    {
        let fits = self.written.as_ref().map_or_else(|| return rule.fits(self.document.original()), |written| return rule.fits(written));
        if !fits
        {
            return Err(AppError::Usage(format!("`{rule}` is not how {} keeps its checksum: the one in it is another; `hex checksum` finds the rule", self.path.display())));
        }
        self.rule = Some(rule);
        return Ok(());
    }

    /// Leave the checksum alone from now on.
    pub fn leave_checksum(&mut self)
    {
        self.rule = None;
    }

    pub fn checksum_rule(&self) -> Option<&ChecksumRule>
    {
        return self.rule.as_ref();
    }

    /// Set the checksum that this rule gives for the bytes as they are. Returns whether it was another.
    pub fn set_checksum(&mut self, rule: &ChecksumRule) -> Result<bool, AppError>
    {
        let value = rule.compute(&self.document).map_err(AppError::Usage)?;
        let stored = rule.stored_in(self.document.end()).ok_or_else(|| return AppError::Usage(format!("the file is too short for `{rule}`")))?;
        if self.document.bytes(stored.start, value.len()).as_deref() == Some(&value)
        {
            return Ok(false);
        }
        self.document.replace("Checksum", stored, &value).map_err(AppError::Usage)?;
        return Ok(true);
    }

    /// The rules that fit the checksum of the file as it was opened, and those of the `others`.
    pub fn checksum_rules(&self, others: &[&Self], goes_on: &(dyn Fn(f32) -> bool + Sync)) -> Result<Vec<ChecksumRule>, AppError>
    {
        let others: Vec<&[u8]> = others.iter().map(|other| return other.held_bytes()).collect::<Result<_, _>>()?;
        return Ok(find_rules(self.held_bytes()?, &others, goes_on));
    }

    /// The bytes that were read, for what needs all of them at once.
    pub fn held_bytes(&self) -> Result<&[u8], AppError>
    {
        return match self.document.original()
        {
            HeldBytes::Memory(bytes) => Ok(bytes),
            HeldBytes::File(_) => Err(AppError::Usage(format!("{} is too large for this", self.path.display()))),
        };
    }

    /// Set the checksum of a save to what its changed bytes need. Left alone when it did not fit before,
    /// or was changed by hand. Returns whether it was set.
    pub fn mend_checksum(&mut self) -> Result<bool, AppError>
    {
        if let Some(rule) = self.rule.filter(|_| return self.document.is_changed())
        {
            return self.set_checksum(&rule);
        }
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
