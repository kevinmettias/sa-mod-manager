//! What a template finds behind the end of the file.
//!
//! The 010 Editor stops there. `ImHex` goes on: what is not there is taken for zeros, and many
//! patterns lean on that, with a last field that a file may leave out. It is let through here
//! too, unless a field is longer than the whole file or there are too many of them, which says
//! that the pattern is not one for this file.

use super::values::Value;
use super::{Machine, Stop};
use crate::field::{Field, FieldValue};
use crate::outcome::Level;
use crate::syntax::Scalar;
use sa_mod_manager_byte_editing::values::{Endian, ValueKind};

/// How many fields may be behind the end.
const MOST_LOST: u32 = 1_000;

impl Machine<'_>
{
    /// Goes past `length` bytes and gives back where they begin.
    pub(crate) fn take_room(&mut self, length: u64) -> Result<u64, Stop>
    {
        let at = self.position;
        if self.section != 0 && !self.is_detached
        {
            self.grow_section(self.section, at.saturating_add(length))?;
        }
        else if !self.is_detached && !self.reader.is_there(at, length)
        {
            let place = self.address(at);
            let wanted = format!("{} wanted at {place:#X}", are_bytes(length));
            let is_possible = length <= self.size() && at.checked_add(length).is_some();
            if self.is_template() || !is_possible || self.lost == MOST_LOST
            {
                return Err(self.fault(format!("{wanted}, but nothing can be read there; the file has {}", bytes_of(self.size()))));
            }
            if self.lost == 0
            {
                self.say(Level::Warning, format!("{wanted}, but the file has only {}; what is not there is taken for zeros", bytes_of(self.size())));
            }
            self.lost = self.lost.saturating_add(1);
        }
        self.position = at.saturating_add(length);
        return Ok(at);
    }

    /// One plain value of the file. For a pattern there are zeros behind its end.
    pub(crate) fn scalar_at(&mut self, at: u64, scalar: Scalar, endian: Endian) -> Option<Value>
    {
        let found = if self.section == 0 { self.reader.scalar(at, scalar, endian) } else { None };
        if found.is_some() || self.is_template()
        {
            return found;
        }
        let bytes = self.bytes_at(at, usize::try_from(scalar.length()).ok()?)?;
        return Some(super::reading::decode(&bytes, scalar, endian));
    }

    /// The same for several bytes.
    pub(crate) fn bytes_at(&mut self, at: u64, length: usize) -> Option<Vec<u8>>
    {
        if self.section != 0
        {
            let own = self.section_bytes(self.section).get(usize::try_from(at).unwrap_or(usize::MAX)..).unwrap_or_default();
            let mut bytes = own.get(..length.min(own.len())).unwrap_or_default().to_vec();
            bytes.resize(length, 0);
            return Some(bytes);
        }
        let found = self.reader.bytes(at, length);
        if found.is_some() || self.is_template()
        {
            return found;
        }
        let left = usize::try_from(self.end().saturating_sub(at)).unwrap_or(usize::MAX).min(length);
        let mut bytes = if left > 0 { self.reader.bytes(at, left).unwrap_or_default() } else { Vec::new() };
        bytes.resize(length, 0);
        return Some(bytes);
    }

    /// The same where nothing is made up, and nothing stands for what is not there.
    pub(super) fn bytes_that_are_there(&mut self, at: u64, length: u64) -> Option<Vec<u8>>
    {
        let last = at.checked_add(length).filter(|last| return *last <= self.end())?;
        return self.bytes_at(at, usize::try_from(last.saturating_sub(at)).ok()?);
    }

    /// Only what is in the file is handed out, since whoever gets it reads there.
    pub(super) fn cut_to_file(&self, mut field: Field) -> Option<Field>
    {
        let end = self.reader.end();
        if field.at.saturating_add(field.length) <= end
        {
            return Some(field);
        }
        let left = end.saturating_sub(field.at);
        if left == 0 && field.children.is_empty()
        {
            return None;
        }
        if let FieldValue::Row { count, .. } = &mut field.value
        {
            let width = field.length.checked_div(*count).unwrap_or_default();
            *count = left.checked_div(width).unwrap_or_default();
        }
        else if !matches!(field.value, FieldValue::Group | FieldValue::One(ValueKind::Text(_)))
        {
            field.value = FieldValue::One(ValueKind::Bytes);
        }
        field.at = field.at.min(end);
        field.length = field.length.min(left);
        return Some(field);
    }
}

pub(super) fn bytes_of(count: u64) -> String
{
    return if count == 1 { "1 byte".to_string() } else { format!("{count} bytes") };
}

fn are_bytes(count: u64) -> String
{
    return format!("{} {}", bytes_of(count), if count == 1 { "is" } else { "are" });
}
