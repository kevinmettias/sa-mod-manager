//! The barriers on the roads out of the open part of the map: two placement
//! files in the game's archive, which the story takes away one after the other.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "Closed areas".

use crate::archive::{MAIN_ARCHIVE, ReadArchive, entries};
use crate::{CodecError, read_u32};

/// The barrier codecs, with the placement file behind each.
const CODECS: [(&str, &str); 2] = [
    ("gta-sa.san-fierro-barrier-positions", "barriers1.ipl"),
    ("gta-sa.las-venturas-barrier-positions", "barriers2.ipl"),
];

const INSTANCE_BYTES: usize = 40;
const COUNT_OFFSET: usize = 4;
const INSTANCES_OFFSET: usize = 28;

/// Largest placement file read; the game's own take a few sectors.
const MAX_FILE_BYTES: usize = 1024 * 1024;

/// Whether a position codec reads barriers.
#[must_use]
pub fn is_barrier_codec(codec_id: &str) -> bool
{
    return file_of(codec_id).is_some();
}

fn file_of(codec_id: &str) -> Option<&'static str>
{
    return CODECS.iter().find(|(id, _)| return *id == codec_id).map(|(_, file)| return *file);
}

/// The placement file behind a barrier codec.
///
/// # Errors
///
/// When the codec is none of them, or the archive does not have the file.
pub fn barrier_file(codec_id: &str, read: ReadArchive<'_>) -> Result<Vec<u8>, CodecError>
{
    let file = file_of(codec_id).ok_or_else(|| return CodecError::new(format!("codec `{codec_id}` reads no barriers")))?;
    let found = entries(read, |name| return name.eq_ignore_ascii_case(file))?;
    let bytes = found.first().filter(|entry| return entry.length <= MAX_FILE_BYTES);
    return bytes
        .and_then(|entry| return read(entry.offset, entry.length))
        .ok_or_else(|| return CodecError::new(format!("`{MAIN_ARCHIVE}` has no readable `{file}`")));
}

/// Where each barrier stands.
///
/// # Errors
///
/// As [`barrier_file`], and when the file is no binary placement file.
pub fn barrier_positions(codec_id: &str, read: ReadArchive<'_>) -> Result<Vec<[f64; 2]>, CodecError>
{
    let bytes = barrier_file(codec_id, read)?;
    let positions = positions_in(&bytes).filter(|positions| return !positions.is_empty());
    return positions.ok_or_else(|| return CodecError::new(format!("codec `{codec_id}` finds no barrier in its file")));
}

fn positions_in(bytes: &[u8]) -> Option<Vec<[f64; 2]>>
{
    if !bytes.starts_with(b"bnry")
    {
        return None;
    }
    let count = usize::try_from(read_u32(bytes, COUNT_OFFSET)?).ok()?;
    let start = usize::try_from(read_u32(bytes, INSTANCES_OFFSET)?).ok()?;
    if count > bytes.len() / INSTANCE_BYTES
    {
        return None;
    }
    let number = |offset: usize| {
        return Some(f64::from(f32::from_bits(read_u32(bytes, offset)?))).filter(|number| return number.is_finite());
    };
    return (0..count)
        .map(|index| {
            let instance = start.checked_add(index.checked_mul(INSTANCE_BYTES)?)?;
            return Some([number(instance)?, number(instance.checked_add(4)?)?]);
        })
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    const CODEC: &str = "gta-sa.san-fierro-barrier-positions";

    /// An archive with one file in its second sector.
    fn archive(name: &str, file: &[u8]) -> Vec<u8>
    {
        let mut bytes = [b"VER2".as_slice(), &1u32.to_le_bytes(), &1u32.to_le_bytes(), &1u16.to_le_bytes(), &[0, 0]].concat();
        bytes.extend(name.bytes());
        bytes.resize(2048, 0);
        bytes.extend(file);
        bytes.resize(4096, 0);
        return bytes;
    }

    fn placements(places: &[[f32; 2]]) -> Vec<u8>
    {
        let count = u32::try_from(places.len()).expect("a few");
        let mut bytes = [b"bnry".as_slice(), &count.to_le_bytes()].concat();
        bytes.resize(INSTANCES_OFFSET, 0);
        bytes.extend(76u32.to_le_bytes());
        bytes.resize(76, 0);
        for [x, y] in places
        {
            bytes.extend([x.to_le_bytes(), y.to_le_bytes()].concat());
            bytes.resize(bytes.len().strict_add(32), 0);
        }
        return bytes;
    }

    fn read_from(archive: Vec<u8>) -> impl Fn(u64, usize) -> Option<Vec<u8>>
    {
        return move |offset, length| {
            let start = usize::try_from(offset).ok()?;
            return archive.get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
        };
    }

    #[test]
    fn barriers_stand_where_their_file_puts_them()
    {
        let read = read_from(archive("BARRIERS1.IPL", &placements(&[[10.5, -20.0], [30.0, 40.25]])));
        assert_eq!(barrier_positions(CODEC, &read).expect("two barriers"), [[10.5, -20.0], [30.0, 40.25]]);
        assert!(is_barrier_codec(CODEC) && !is_barrier_codec("gta-sa.oyster-positions"));
    }

    #[test]
    fn a_file_that_is_missing_empty_or_foreign_is_a_reason()
    {
        let refusal = |archive: Vec<u8>| return barrier_positions(CODEC, &read_from(archive)).expect_err("refused").to_string();
        assert!(refusal(archive("other.ipl", &[])).contains("no readable `barriers1.ipl`"));
        assert!(refusal(archive("barriers1.ipl", &placements(&[]))).contains("no barrier"));
        assert!(refusal(archive("barriers1.ipl", b"inst\n1, 2, 3")).contains("no barrier"));
        assert!(refusal(b"VER1".to_vec()).contains("header"));
    }
}
