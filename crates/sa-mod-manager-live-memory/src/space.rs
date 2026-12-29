//! What a running program looks like from here: stretches of memory with gaps between
//! them, and the files that were loaded into some of them.

use sa_mod_manager_byte_editing::source::ByteSource;
pub use sa_mod_manager_machine_code::Width;

/// A program or a library, where the system put it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module
{
    pub name: String,
    pub path: String,
    pub base: u64,
    pub size: u64,
}

impl Module
{
    #[must_use]
    pub fn holds(&self, at: u64) -> bool
    {
        return at >= self.base && at < self.base.saturating_add(self.size);
    }
}

/// Memory that belongs together and may be used in the same ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region
{
    pub at: u64,
    pub size: u64,
    pub is_writable: bool,
    pub is_executable: bool,
    /// It shows a file, and is not memory of the program's own.
    pub is_mapped: bool,
}

impl Region
{
    #[must_use]
    pub fn end(&self) -> u64
    {
        return self.at.saturating_add(self.size);
    }
}

/// The memory of one program.
pub trait Space: Sync
{
    fn width(&self) -> Width;

    /// The program itself first, then its libraries.
    fn modules(&self) -> &[Module];

    /// What can be read, in ascending order.
    fn regions(&self) -> Vec<Region>;

    /// Fill `into` with what stands from `at` on. `false` where not all of it can be read.
    fn read(&self, at: u64, into: &mut [u8]) -> bool;

    /// Put `bytes` there, also where the program itself may not write.
    ///
    /// # Errors
    /// When the program was opened for reading alone, or nothing is there.
    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), String>;

    /// Memory of our own in the program that it can run, near a place where a short jump has to reach it.
    ///
    /// # Errors
    /// When there is none to be had.
    fn reserve(&self, near: Option<u64>, size: usize) -> Result<u64, String>;

    /// Give back what was reserved.
    ///
    /// # Errors
    /// When nothing was reserved there.
    fn release(&self, at: u64) -> Result<(), String>;

    /// The bytes of a place, or nothing where not all of them can be read.
    fn bytes(&self, at: u64, length: usize) -> Option<Vec<u8>>
    {
        let mut bytes = vec![0; length];
        return self.read(at, &mut bytes).then_some(bytes);
    }

    /// The address that stands at a place.
    fn pointer(&self, at: u64) -> Option<u64>
    {
        let mut eight = [0_u8; 8];
        let own = eight.get_mut(..self.width().pointer_bytes())?;
        return self.read(at, own).then(|| return u64::from_le_bytes(eight));
    }

    /// One past the last address that a program of this kind can use.
    fn end(&self) -> u64
    {
        return match self.width()
        {
            Width::Bits32 => 0x1_0000_0000,
            Width::Bits64 => 0x8000_0000_0000,
        };
    }

    fn module(&self, name: &str) -> Option<&Module>
    {
        return self.modules().iter().find(|module| return module.name.eq_ignore_ascii_case(name));
    }

    /// `game.exe+0x1234` for a place in a module, and the bare address elsewhere.
    fn name_of(&self, at: u64) -> String
    {
        let module = self.modules().iter().find(|module| return module.holds(at));
        return match module
        {
            Some(module) => format!("{}+0x{:X}", module.name, at.saturating_sub(module.base)),
            None => format!("0x{at:X}"),
        };
    }
}

/// The memory of a program as bytes, for whatever reads those: a byte view, a template, a search.
#[derive(Clone, Copy)]
pub struct SpaceBytes<'space>(pub &'space dyn Space);

impl ByteSource for SpaceBytes<'_>
{
    fn end(&self) -> u64
    {
        return self.0.end();
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        return self.0.read(at, into);
    }
}
