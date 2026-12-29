//! Where bytes come from: a file, a piece of memory of this program, or anything else
//! that can say what stands at a place.

use std::fs::File;
use std::io;
use std::path::Path;

/// Bytes that can be read at any place. A place may have none: a running program has
/// gaps between what it uses.
pub trait ByteSource
{
    /// The first place that can have a byte. A piece that was read out of something larger begins later than 0.
    fn begin(&self) -> u64
    {
        return 0;
    }

    /// One past the last place that can have a byte.
    fn end(&self) -> u64;

    /// Fill `into` with what stands from `at` on. `false` where not all of it can be read.
    fn read(&self, at: u64, into: &mut [u8]) -> bool;

    /// The bytes of a place, or nothing where not all of them can be read.
    fn bytes(&self, at: u64, length: usize) -> Option<Vec<u8>>
    {
        let last = at.checked_add(u64::try_from(length).ok()?)?;
        if last > self.end()
        {
            return None;
        }
        let mut bytes = vec![0; length];
        return self.read(at, &mut bytes).then_some(bytes);
    }

    /// As many of the bytes from `at` on as there are before the end.
    fn bytes_up_to(&self, at: u64, length: usize) -> Vec<u8>
    {
        let left = usize::try_from(self.end().saturating_sub(at)).unwrap_or(usize::MAX);
        return self.bytes(at, length.min(left)).unwrap_or_default();
    }
}

impl ByteSource for [u8]
{
    fn end(&self) -> u64
    {
        return u64::try_from(self.len()).unwrap_or(u64::MAX);
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        let from = usize::try_from(at).ok().and_then(|from| return self.get(from..));
        let Some(found) = from.and_then(|rest| return rest.get(..into.len())) else
        {
            return false;
        };
        into.copy_from_slice(found);
        return true;
    }
}

impl ByteSource for Vec<u8>
{
    fn end(&self) -> u64
    {
        return self.as_slice().end();
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        return self.as_slice().read(at, into);
    }
}

/// Bytes that were read at one moment out of something larger, at the places that they have there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copied
{
    pub at: u64,
    pub bytes: Vec<u8>,
}

impl ByteSource for Copied
{
    fn begin(&self) -> u64
    {
        return self.at;
    }

    fn end(&self) -> u64
    {
        return self.at.saturating_add(self.bytes.end());
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        return at.checked_sub(self.at).is_some_and(|at| return self.bytes.read(at, into));
    }
}

impl<Source: ByteSource + ?Sized> ByteSource for &Source
{
    fn begin(&self) -> u64
    {
        return (**self).begin();
    }

    fn end(&self) -> u64
    {
        return (**self).end();
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        return (**self).read(at, into);
    }
}

/// A file that is read where it is looked at, so that its size does not matter.
#[derive(Debug)]
pub struct FileBytes
{
    file: File,
    length: u64,
}

impl FileBytes
{
    /// # Errors
    /// When the file cannot be opened.
    pub fn open(path: &Path) -> io::Result<Self>
    {
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        return Ok(Self { file, length });
    }

    #[cfg(windows)]
    fn read_some(&self, at: u64, into: &mut [u8]) -> io::Result<usize>
    {
        return std::os::windows::fs::FileExt::seek_read(&self.file, into, at);
    }

    #[cfg(unix)]
    fn read_some(&self, at: u64, into: &mut [u8]) -> io::Result<usize>
    {
        return std::os::unix::fs::FileExt::read_at(&self.file, into, at);
    }
}

impl ByteSource for FileBytes
{
    fn end(&self) -> u64
    {
        return self.length;
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        let mut done = 0_usize;
        while let Some(rest) = into.get_mut(done..).filter(|rest| return !rest.is_empty())
        {
            let place = at.saturating_add(u64::try_from(done).unwrap_or(u64::MAX));
            match self.read_some(place, rest)
            {
                Ok(read) if read > 0 => done = done.saturating_add(read),
                Err(fault) if fault.kind() == io::ErrorKind::Interrupted => {}
                _ => return false,
            }
        }
        return true;
    }
}
