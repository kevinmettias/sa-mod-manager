//! The instructions of x86 and x64 programs as text, and text as instructions. Nothing
//! here reads a program: it is handed bytes and the place they stand at.

pub mod image;
pub mod reading;
pub mod writing;

/// How wide the addresses of a program are, which decides what its bytes mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width
{
    Bits32,
    Bits64,
}

impl Width
{
    /// The width whose addresses are `bytes` long.
    #[must_use]
    pub fn of_pointer(bytes: usize) -> Option<Self>
    {
        return [Self::Bits32, Self::Bits64].into_iter().find(|width| return width.pointer_bytes() == bytes);
    }

    #[must_use]
    pub fn bits(self) -> u32
    {
        return match self
        {
            Self::Bits32 => 32,
            Self::Bits64 => 64,
        };
    }

    #[must_use]
    pub fn pointer_bytes(self) -> usize
    {
        return match self
        {
            Self::Bits32 => 4,
            Self::Bits64 => 8,
        };
    }
}
