//! What is wrong with a template, and where in its text.

use std::fmt;

/// Why a template could not be read, or where it stopped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fault
{
    pub line: usize,
    pub column: usize,
    /// The other file it is in, when it is not in the template itself.
    pub file: Option<String>,
    pub message: String,
}

impl fmt::Display for Fault
{
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        if let Some(file) = &self.file
        {
            write!(into, "{file}, ")?;
        }
        return write!(into, "line {}: {}", self.line, self.message);
    }
}

impl std::error::Error for Fault {}

/// A place in the text of a template or of a file it asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Place
{
    pub line: u32,
    pub column: u32,
    /// Which of the files; the template itself is the first.
    pub file: u32,
}

/// A fault before the name of its file is looked up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refusal
{
    pub place: Place,
    pub message: String,
}

impl Refusal
{
    pub fn new(place: Place, message: impl Into<String>) -> Self
    {
        return Self { place, message: message.into() };
    }

    /// `files` are the names of the files, in the order in which places count them.
    pub fn into_fault(self, files: &[String]) -> Fault
    {
        let number = usize::try_from(self.place.file).unwrap_or_default();
        return Fault {
            line: usize::try_from(self.place.line).unwrap_or_default(),
            column: usize::try_from(self.place.column).unwrap_or_default(),
            file: files.get(number).filter(|_| return number > 0).cloned(),
            message: self.message,
        };
    }
}

/// How much of the stack a template may take. A thread of its own has two megabytes and the
/// first thread of a program one, and whoever calls is somewhere on it already.
pub(crate) const STACK_BYTES: usize = 480 << 10;

/// The stretch of the stack that something nested may take.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stack
{
    start: usize,
    bytes: usize,
    /// Whether it was too short once.
    pub is_used_up: bool,
}

impl Stack
{
    /// `bytes` from where the caller stands.
    pub fn new(bytes: usize) -> Self
    {
        return Self { start: stack_place(), bytes, is_used_up: false };
    }

    pub fn has_room(&mut self) -> bool
    {
        self.is_used_up |= self.start.abs_diff(stack_place()) > self.bytes;
        return !self.is_used_up;
    }
}

/// Where the stack stands. Two of these tell how much was used between them, which holds
/// in every build, unlike a count of how deep something is nested.
#[inline(never)]
pub(crate) fn stack_place() -> usize
{
    let marker = 0_u8;
    return std::hint::black_box(std::ptr::from_ref(&marker)).addr();
}
