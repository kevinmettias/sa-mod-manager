//! Packfiles in the layout of the Remastered, for the tests of what reads one.

const SECTION: usize = 0x1000;
const NOT_PACKED: [u8; 8] = [0xFF; 8];

/// How an archive keeps its files.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Keeping
{
    /// As they are.
    Plain,
    /// Packed, each right behind the one before, as in a container.
    Condensed,
    /// Packed, each at the start of a section.
    Spaced,
}

fn long(number: usize) -> [u8; 8]
{
    return u64::try_from(number).expect("a small archive").to_le_bytes();
}

/// One LZ4 block that packs nothing, behind its header.
fn packed(bytes: &[u8]) -> Vec<u8>
{
    let size = |number: usize| return u32::try_from(number).expect("a small file").to_le_bytes();
    let mut block = match bytes.len().checked_sub(15)
    {
        None => vec![u8::try_from(bytes.len() << 4).expect("a short run")],
        Some(more) => [vec![0xF0], vec![255; more / 255], vec![u8::try_from(more % 255).expect("a remainder")]].concat(),
    };
    block.extend(bytes);
    let head = [0x0FEE_DBEE_u32.to_le_bytes(), 0x00BA_DBEE_u32.to_le_bytes(), size(block.len()), size(bytes.len())];
    return [head.concat(), block].concat();
}

/// An archive with these files. An empty one is never packed.
pub(super) fn archive_of(files: &[(&str, &[u8])], keeping: Keeping) -> Vec<u8>
{
    let (mut index, mut names, mut data) = (Vec::new(), Vec::new(), Vec::new());
    let mut unpacked = 0_usize;
    for (name, bytes) in files
    {
        let is_packed = keeping != Keeping::Plain && !bytes.is_empty();
        let stored = if is_packed { packed(bytes) } else { bytes.to_vec() };
        let packed_length = if is_packed { long(stored.len()) } else { NOT_PACKED };
        index.extend([long(names.len()), long(0), long(unpacked), long(bytes.len()), packed_length, long(0)].concat());
        names.extend(name.bytes().chain([0]));
        data.extend(stored);
        unpacked = unpacked.saturating_add(bytes.len());
        if keeping == Keeping::Spaced
        {
            data.resize(data.len().next_multiple_of(SECTION), 0);
        }
    }
    let names_at = SECTION.saturating_add(index.len()).next_multiple_of(SECTION);
    let data_at = names_at.saturating_add(names.len()).next_multiple_of(SECTION);
    let size = data_at.saturating_add(data.len());
    let (flags, packed_size) = match keeping
    {
        Keeping::Plain => (0_u32, NOT_PACKED),
        Keeping::Condensed => (0x4803, long(data.len())),
        Keeping::Spaced => (0x4801, long(data.len())),
    };
    let mut archive = [0x5189_0ACE_u32.to_le_bytes(), 6_u32.to_le_bytes()].concat();
    archive.resize(0x14C, 0);
    archive.extend(flags.to_le_bytes());
    archive.resize(0x158, 0);
    archive.extend([long(files.len()), long(size), long(index.len()), long(names.len()), long(unpacked), packed_size].concat());
    for (start, section) in [(SECTION, index), (names_at, names), (data_at, data)]
    {
        archive.resize(start, 0);
        archive.extend(section);
    }
    return archive;
}

/// An archive of containers, each an archive with files of its own.
pub(super) fn container_archive(containers: &[(&str, &[(&str, &[u8])])]) -> Vec<u8>
{
    let whole: Vec<(String, Vec<u8>)> = containers
        .iter()
        .map(|(name, files)| return (format!("{name}.str2_pc"), archive_of(files, Keeping::Condensed)))
        .collect();
    let files: Vec<(&str, &[u8])> = whole.iter().map(|(name, bytes)| return (name.as_str(), bytes.as_slice())).collect();
    return archive_of(&files, Keeping::Plain);
}

mod tests
{
    use super::*;
    use super::super::vpp::read_nested_entry;

    const FILES: [(&str, &[u8]); 4] = [("First.xtbl", b"the first file"), ("empty.xtbl", b""), ("second.xtbl", &[7; 300]), ("third.xtbl", b"3")];

    #[test]
    fn every_file_is_found_however_the_archive_keeps_them()
    {
        for keeping in [Keeping::Plain, Keeping::Condensed, Keeping::Spaced]
        {
            let archive = archive_of(&FILES, keeping);
            for (name, bytes) in FILES
            {
                assert_eq!(read_nested_entry(&archive, name).expect("the archive reads").as_deref(), Some(bytes), "{name}");
            }
            assert_eq!(read_nested_entry(&archive, "none.xtbl"), Ok(None));
        }
    }

    #[test]
    fn an_archive_without_files_is_read_as_one()
    {
        assert_eq!(read_nested_entry(&archive_of(&[], Keeping::Condensed), "first.xtbl"), Ok(None));
    }

    #[test]
    fn a_packed_file_in_an_archive_that_packs_none_is_refused()
    {
        let mut archive = archive_of(&FILES, Keeping::Plain);
        // The packed size in the first row of the index.
        archive.splice(SECTION.saturating_add(32)..SECTION.saturating_add(40), long(9));
        assert!(read_nested_entry(&archive, "third.xtbl").expect_err("it cannot be right").contains("packed in an archive that is not"));
    }
}
