//! Where versions 4 and 6 of the packfile format keep their fields.

use super::layout::align_up;

pub(super) const MAGIC: u32 = 0x5189_0ACE;

/// The fields two packfile versions keep in different places.
pub(super) struct FormatVersion
{
    pub(super) number: u32,
    pub(super) row_bytes: usize,
    /// Row fields: where the entry's data starts, its size, its compressed size.
    pub(super) offset_at: usize,
    pub(super) length_at: usize,
    pub(super) compressed_at: usize,
    /// Row fields that are zero in every archive the games ship.
    pub(super) zero_at: &'static [usize],
    /// The row field naming the extension, when it has a table of its own.
    pub(super) extension_at: Option<usize>,
    /// Header field: the size of the data section.
    pub(super) data_size_at: usize,
    /// Header field: the compressed size of the data section.
    pub(super) compressed_size_at: usize,
    /// Whether the file is padded to a whole block after its last entry.
    pub(super) is_padded: bool,
    /// The largest archive of this version the game is known to open. Saints
    /// Row 2 ships none past the signed 32-bit range; The Third does.
    pub(super) largest_file: u64,
}

const VERSION_4: FormatVersion = FormatVersion {
    number: 4,
    row_bytes: 28,
    offset_at: 12,
    length_at: 16,
    compressed_at: 20,
    zero_at: &[8, 24],
    extension_at: Some(4),
    data_size_at: 0x168,
    compressed_size_at: 0x16C,
    is_padded: true,
    largest_file: 0x7FFF_FFFF,
};

const VERSION_6: FormatVersion = FormatVersion {
    number: 6,
    row_bytes: 24,
    offset_at: 8,
    length_at: 12,
    compressed_at: 16,
    zero_at: &[4, 20],
    extension_at: None,
    data_size_at: 0x164,
    compressed_size_at: 0x168,
    is_padded: false,
    largest_file: 0xFFFF_FFFE,
};

impl FormatVersion
{
    pub(super) fn from_number(number: u32) -> Result<&'static Self, String>
    {
        return match number
        {
            4 => Ok(&VERSION_4),
            6 => Ok(&VERSION_6),
            other => Err(format!(
                "packfile version {other} cannot be rewritten; only versions 4 and 6 are understood"
            )),
        };
    }

    /// Where the file ends when its last entry ends at `data_end`, both counted
    /// from the start of the data section.
    pub(super) fn file_end(&self, data_end: u64) -> Result<u64, String>
    {
        return if self.is_padded { align_up(data_end) } else { Ok(data_end) };
    }
}
