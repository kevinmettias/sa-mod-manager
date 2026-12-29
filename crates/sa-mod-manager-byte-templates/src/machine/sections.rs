//! Bytes that a pattern makes for itself, to build something in or to keep a list.

use super::nodes::NodeId;
use super::values::Value;
use super::view::View;
use super::{BYTES_IN_A_STEP, Machine, Stop};
use crate::syntax::{Declaration, Scalar};
use sa_mod_manager_byte_editing::values::Endian;

/// How many bytes all the sections of a pattern may have together.
const MOST_BYTES: usize = 64 << 20;
const MOST_SECTIONS: usize = 1 << 16;

/// What is read when a pattern speaks of a place: the file, which is number 0, or a section.
pub(super) type SectionNumber = usize;

impl<'t> Machine<'t>
{
    /// Makes one that is empty and says which number it has.
    pub(crate) fn new_section(&mut self) -> Result<SectionNumber, Stop>
    {
        if self.sections.len() >= MOST_SECTIONS
        {
            return Err(self.limit(format!("the template makes more than {MOST_SECTIONS} sections")));
        }
        self.sections.push(Vec::new());
        return Ok(self.sections.len());
    }

    pub(super) fn section_bytes(&self, number: SectionNumber) -> &[u8]
    {
        return number.checked_sub(1).and_then(|index| return self.sections.get(index)).map_or(&[], Vec::as_slice);
    }

    pub(crate) fn size_of_section(&self, number: SectionNumber) -> u64
    {
        return u64::try_from(self.section_bytes(number).len()).unwrap_or(u64::MAX);
    }

    pub(crate) fn resize_section(&mut self, number: SectionNumber, length: u64) -> Result<(), Stop>
    {
        let others: usize = self.sections.iter().map(Vec::len).sum::<usize>().saturating_sub(self.section_bytes(number).len());
        let length = usize::try_from(length).ok().filter(|length| return others.saturating_add(*length) <= MOST_BYTES);
        let Some(length) = length else
        {
            return Err(self.limit(format!("the sections of the template have more than {MOST_BYTES} bytes")));
        };
        let more = length.saturating_sub(self.section_bytes(number).len());
        self.take_steps(u64::try_from(more).unwrap_or(u64::MAX) / BYTES_IN_A_STEP)?;
        if let Some(section) = number.checked_sub(1).and_then(|index| return self.sections.get_mut(index))
        {
            section.resize(length, 0);
        }
        return Ok(());
    }

    /// Makes a section as large as it has to be for something that is put there.
    pub(super) fn grow_section(&mut self, number: SectionNumber, length: u64) -> Result<(), Stop>
    {
        return if length > self.size_of_section(number) { self.resize_section(number, length) } else { Ok(()) };
    }

    pub(crate) fn write_to_section(&mut self, number: SectionNumber, at: u64, bytes: &[u8]) -> Result<(), Stop>
    {
        if number == 0
        {
            return self.put(at, bytes);
        }
        let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        self.grow_section(number, at.saturating_add(length))?;
        self.pay_for(bytes.len())?;
        let section = number.checked_sub(1).and_then(|index| return self.sections.get_mut(index));
        let own = section.and_then(|section| return section.get_mut(usize::try_from(at).ok()?..)).and_then(|rest| return rest.get_mut(..bytes.len()));
        if let Some(own) = own
        {
            own.copy_from_slice(bytes);
        }
        return Ok(());
    }

    /// A stretch of a section, or of the file when `number` is 0.
    pub(crate) fn bytes_of_section(&mut self, number: SectionNumber, at: u64, length: u64) -> Result<Vec<u8>, Stop>
    {
        let wanted = usize::try_from(length).ok().filter(|length| return *length <= MOST_BYTES);
        let wanted = wanted.ok_or_else(|| return self.limit(format!("the sections of the template have more than {MOST_BYTES} bytes")))?;
        self.pay_for_reading(length)?;
        let around = std::mem::replace(&mut self.section, number);
        let bytes = self.bytes_at(at, wanted);
        self.section = around;
        return Ok(bytes.unwrap_or_default());
    }

    /// Does something with every place in the section of a field, whatever is read now.
    pub(super) fn where_it_is<Found>(&mut self, node: NodeId, act: impl FnOnce(&mut Self) -> Result<Found, Stop>) -> Result<Found, Stop>
    {
        let around = std::mem::replace(&mut self.section, self.nodes.get(node).section);
        let found = act(self);
        self.section = around;
        return found;
    }

    /// `u32 x @ 0 in section;`
    pub(super) fn place_in_section(&mut self, declaration: &'t Declaration, number: i128) -> Result<super::Flow, Stop>
    {
        let known = usize::try_from(number).ok().filter(|number| return *number <= self.sections.len());
        let number = known.ok_or_else(|| return self.fault(format!("there is no section {number}")))?;
        self.warn_once("what the template builds in sections of its own is no part of the file and not shown");
        let at = declaration.at.as_ref().map_or(Ok(0), |at| return self.whole(at))?;
        let at = u64::try_from(at).map_err(|_| return self.fault(format!("{at} is no place in a section")))?;
        let around = (self.section, self.view, self.position, self.bits.take());
        self.section = number;
        self.view = View { start: 0, base: 0, endian: self.view.endian };
        self.position = at;
        let placed = self.place_and_dress(declaration);
        (self.section, self.view, self.position, self.bits) = around;
        return placed;
    }

    /// Writes a number where a field of a section is, or of a file that may be changed.
    pub(super) fn write_scalar(&mut self, node: NodeId, at: u64, value: &Value, scalar: Scalar, endian: Endian) -> Result<(), Stop>
    {
        let bytes = super::reading::encode(value, scalar, endian);
        return self.write_to_section(self.nodes.get(node).section, at, &bytes);
    }
}
