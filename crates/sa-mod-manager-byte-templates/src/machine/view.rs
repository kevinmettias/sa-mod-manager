//! How the file looks to the template that is running. One that another template placed in
//! the middle of a file takes that place for the beginning.

use super::Machine;
use sa_mod_manager_byte_editing::values::Endian;

#[derive(Clone, Copy, Debug)]
pub(crate) struct View
{
    /// Where the file begins, as the source counts.
    pub start: u64,
    /// The address that this place has.
    pub base: u64,
    /// The order of bytes that the whole file is said to have.
    pub endian: Endian,
}

impl Machine<'_>
{
    /// Takes the place of now for the beginning of a file. What it gives back undoes that.
    pub(super) fn begin_file(&mut self, endian: Endian) -> (View, Endian)
    {
        let around = (self.view, self.endian);
        self.view = View { start: self.position, base: 0, endian };
        self.endian = endian;
        return around;
    }

    pub(super) fn end_file(&mut self, around: (View, Endian))
    {
        (self.view, self.endian) = around;
    }

    /// How many bytes the file has.
    pub(crate) fn size(&self) -> u64
    {
        return self.end().saturating_sub(self.view.start);
    }

    /// Whether what runs now stands in no structure and no function.
    pub(super) fn is_at_top(&self) -> bool
    {
        return self.frames.last().is_none_or(|frame| return frame.is_file);
    }
}
