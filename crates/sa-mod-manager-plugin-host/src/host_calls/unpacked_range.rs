//! Unpacking a part of a file for a module. The archives of some games have gigabytes that
//! are packed, and a module takes twenty times as long for them as the host.

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::ops::Range;
use std::sync::LazyLock;

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::inflate_flags::{TINFL_FLAG_HAS_MORE_INPUT, TINFL_FLAG_IGNORE_ADLER32, TINFL_FLAG_PARSE_ZLIB_HEADER, TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF};
use miniz_oxide::inflate::core::{DecompressorOxide, decompress};
use sa_mod_manager_lz4_block::unpack_part;
use sa_mod_manager_plugin_contract::host_files;
use wasmtime::{Caller, Extern};

use super::recent_streams::RecentStreams;
use super::{opened_file, read_contained_range, read_file_error_code};
use crate::SandboxHost;

/// The raw streams that modules asked for lately.
pub(super) static RECENT: LazyLock<RecentStreams> = LazyLock::new(RecentStreams::default);

/// A raw stream says nowhere how much comes out of it. It is at most so much, and it goes
/// through a window of this size, which has to be a power of two that a stream can look back.
const MOST_UNPACKED: usize = 256 * 1024 * 1024;
const WINDOW: usize = 256 * 1024;

/// How much of a large block is read at once.
const READ_AHEAD: usize = 1024 * 1024;

/// Unpack a zlib stream into `out`, as much of it as goes in there. How many bytes that is;
/// `None` for one that is damaged or ends too early.
fn unpack(packed: &[u8], out: &mut [u8]) -> Option<usize>
{
    // The sum at the end is not looked at: often only the beginning is wanted.
    let flags = TINFL_FLAG_PARSE_ZLIB_HEADER | TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF | TINFL_FLAG_IGNORE_ADLER32;
    let (status, _, written) = decompress(&mut DecompressorOxide::new(), packed, out, 0, flags);
    // Some games leave the end of a stream away. All that was asked for is there then.
    let is_full = written == out.len();
    return (is_full || matches!(status, TINFLStatus::Done | TINFLStatus::HasMoreOutput)).then_some(written);
}

/// The place in a module's memory from `start` on.
fn place(start: i32, length: i32) -> Option<Range<usize>>
{
    let start = usize::try_from(start).ok()?;
    return Some(start..start.checked_add(usize::try_from(length).ok()?)?);
}

/// The path that lies at such a place.
fn path_at(memory: &[u8], start: i32, length: i32) -> Result<String, i32>
{
    let text = place(start, length).and_then(|place| return memory.get(place)).and_then(|text| return std::str::from_utf8(text).ok());
    return text.map(str::to_string).ok_or(host_files::DENIED);
}

pub(super) fn host_read_unpacked_range(mut caller: Caller<'_, SandboxHost>, path_ptr: i32, path_len: i32, offset: i64, length: i64, out_ptr: i32, out_cap: i32) -> i32
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return host_files::UNAVAILABLE;
    };
    let packed = path_at(memory.data(&caller), path_ptr, path_len).and_then(|path| {
        let length = usize::try_from(length).ok().filter(|_| return offset >= 0).ok_or(host_files::INVALID_RANGE)?;
        return read_contained_range(&caller.data().folder, &path, offset, length).map_err(read_file_error_code);
    });
    let packed = match packed
    {
        Ok(packed) => packed,
        Err(code) => return code,
    };
    let Some(out) = place(out_ptr, out_cap).and_then(|place| return memory.data_mut(&mut caller).get_mut(place)) else
    {
        return host_files::UNAVAILABLE;
    };
    return written_or(unpack(&packed, out));
}

/// Consume just the first raw stream in a bounded range. Unlike a prefix
/// read, both a truncated stream and one that unpacks to more than `most` fail.
fn raw_stream(mut input: impl BufRead, most: usize) -> Option<Vec<u8>>
{
    let mut decoder = DecompressorOxide::new();
    // What comes out is written round and round in here and taken from there, so that no room
    // has to be made for more than there is.
    let mut window = vec![0; WINDOW];
    let (mut at, mut out) = (0_usize, Vec::new());
    loop
    {
        let bytes = input.fill_buf().ok()?;
        if bytes.is_empty()
        {
            return None;
        }
        let (status, used, written) = decompress(&mut decoder, bytes, &mut window, at, TINFL_FLAG_HAS_MORE_INPUT);
        out.extend_from_slice(window.get(at..at.checked_add(written)?)?);
        if out.len() > most
        {
            return None;
        }
        at = at.checked_add(written)? % WINDOW;
        input.consume(used);
        match status
        {
            TINFLStatus::Done =>
            {
                out.shrink_to_fit();
                return Some(out);
            }
            TINFLStatus::HasMoreOutput => {}
            TINFLStatus::NeedsMoreInput if used > 0 => {}
            _ => return None,
        }
    }
}

pub(super) fn host_read_deflate_range(mut caller: Caller<'_, SandboxHost>, path_ptr: i32, path_len: i32, offset: i64, length: i64, skip: i64, out_ptr: i32, out_cap: i32) -> i32
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return host_files::UNAVAILABLE;
    };
    let stream = path_at(memory.data(&caller), path_ptr, path_len).and_then(|path| {
        let [offset, length, skip] = [offset, length, skip].map(|number| return u64::try_from(number).map_err(|_| return host_files::INVALID_RANGE));
        let (offset, length, skip) = (offset?, length?, usize::try_from(skip?).map_err(|_| return host_files::INVALID_RANGE)?);
        let opened = opened_file(&caller.data().folder, &path).map_err(read_file_error_code)?;
        let key = (opened.place.clone(), opened.length, opened.changed, offset);
        let unpack = || {
            let mut file = opened.file.try_clone().ok()?;
            file.seek(SeekFrom::Start(offset)).ok()?;
            return raw_stream(BufReader::with_capacity(128 * 1024, file.take(length)), MOST_UNPACKED);
        };
        return Ok((RECENT.stream(&key, unpack).ok_or(host_files::DAMAGED)?, skip));
    });
    let (stream, skip) = match stream
    {
        Ok(stream) => stream,
        Err(code) => return code,
    };
    let left = stream.get(skip..).unwrap_or_default();
    let out = place(out_ptr, out_cap).and_then(|place| return memory.data_mut(&mut caller).get_mut(place));
    let Some(out) = out.and_then(|out| return out.get_mut(..left.len().min(usize::try_from(out_cap).ok()?))) else
    {
        return host_files::UNAVAILABLE;
    };
    out.copy_from_slice(left.get(..out.len()).unwrap_or_default());
    return i32::try_from(left.len()).unwrap_or(host_files::TOO_LARGE);
}

pub(super) fn host_read_lz4_range(mut caller: Caller<'_, SandboxHost>, path_ptr: i32, path_len: i32, offset: i64, length: i64, skip: i64, out_ptr: i32, out_cap: i32) -> i32
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return host_files::UNAVAILABLE;
    };
    let packed = path_at(memory.data(&caller), path_ptr, path_len).and_then(|path| {
        let [offset, length, skip] = [offset, length, skip].map(|number| return u64::try_from(number).map_err(|_| return host_files::INVALID_RANGE));
        let (offset, length, skip) = (offset?, length?, skip?);
        let opened = opened_file(&caller.data().folder, &path).map_err(read_file_error_code)?;
        let mut file = opened.file.try_clone().map_err(|_| return host_files::UNAVAILABLE)?;
        file.seek(SeekFrom::Start(offset)).map_err(|_| return host_files::UNAVAILABLE)?;
        // A block can have hundreds of megabytes, so it is not read at once.
        return Ok((BufReader::with_capacity(READ_AHEAD, file.take(length)), skip));
    });
    let (mut packed, skip) = match packed
    {
        Ok(packed) => packed,
        Err(code) => return code,
    };
    let Some(out) = place(out_ptr, out_cap).and_then(|place| return memory.data_mut(&mut caller).get_mut(place)) else
    {
        return host_files::UNAVAILABLE;
    };
    return written_or(unpack_part(&mut packed, skip, out).ok());
}

/// How many bytes were written, or that what was read is damaged.
fn written_or(written: Option<usize>) -> i32
{
    return match written
    {
        Some(written) => i32::try_from(written).unwrap_or(host_files::TOO_LARGE),
        None => host_files::DAMAGED,
    };
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use miniz_oxide::deflate::compress_to_vec_zlib;

    #[test]
    fn a_raw_stream_stops_at_its_end_and_must_be_whole()
    {
        // More than goes through the window at once.
        let original: Vec<u8> = (0..700_000_u32).flat_map(|number| return (number / 7).to_le_bytes()).collect();
        assert!(original.len() > WINDOW * 4);
        let packed = miniz_oxide::deflate::compress_to_vec(&original, 6);
        let padded = [packed.clone(), vec![42; 400]].concat();
        let input = BufReader::with_capacity(31, padded.as_slice());
        assert_eq!(raw_stream(input, MOST_UNPACKED).as_ref(), Some(&original));
        assert_eq!(raw_stream(packed.as_slice(), original.len()).as_ref(), Some(&original));
        assert_eq!(raw_stream(&packed[..packed.len() - 1], MOST_UNPACKED), None);
        assert_eq!(raw_stream(packed.as_slice(), original.len() - 1), None);
        assert_eq!(raw_stream(&b"bad stream"[..], MOST_UNPACKED), None);
    }

    #[test]
    fn as_much_is_unpacked_as_there_is_room_for()
    {
        let whole: Vec<u8> = (0..200_000_u32).map(|number| return u8::try_from(number / 7 % 251).unwrap_or(0)).collect();
        let packed = compress_to_vec_zlib(&whole, 6);
        let mut out = vec![0; whole.len()];
        assert_eq!(unpack(&packed, &mut out), Some(whole.len()));
        assert_eq!(out, whole);
        // An archive fills the rest of a block, and that is no part of the stream.
        assert_eq!(unpack(&[packed.clone(), vec![0; 900]].concat(), &mut vec![0; whole.len()]), Some(whole.len()));
        let mut beginning = vec![0; 1000];
        assert_eq!(unpack(&packed, &mut beginning), Some(1000));
        assert_eq!(Some(beginning.as_slice()), whole.get(..1000));
        assert_eq!(unpack(packed.get(..packed.len() / 2).expect("some"), &mut out), None, "it ends too early");
        assert_eq!(unpack(b"no stream at all", &mut out), None);
    }

    #[test]
    fn a_stream_without_its_end_is_good_for_what_is_in_it()
    {
        use miniz_oxide::deflate::core::{CompressorOxide, TDEFLFlush, compress};
        let mut packed = vec![0; 200];
        let (_, _, length) = compress(&mut CompressorOxide::default(), b"all of the file, all of the file", &mut packed, TDEFLFlush::Sync);
        packed.truncate(length);
        assert_eq!(unpack(&packed, &mut [0; 32]), Some(32));
        assert_eq!(unpack(&packed, &mut [0; 33]), None, "there is one byte less");
    }
}
