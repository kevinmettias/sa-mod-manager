//! Bytes that a module leaves in its memory for the host, because they are too many for
//! a text.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct MemoryPlace
{
    ptr: u32,
    len: u32,
}

impl MemoryPlace
{
    /// The bytes there. `memory` is the module's linear memory, and `what` what it said
    /// is there.
    pub(crate) fn bytes<'a>(&self, what: &str, memory: &'a [u8]) -> Result<&'a [u8], String>
    {
        let Self { ptr, len } = *self;
        let place = usize::try_from(ptr).ok().zip(usize::try_from(len).ok());
        return place
            .and_then(|(start, length)| return memory.get(start..start.checked_add(length)?))
            .ok_or_else(|| return format!("{what} at {ptr} with {len} bytes lies outside the module's {} bytes of memory", memory.len()));
    }
}
