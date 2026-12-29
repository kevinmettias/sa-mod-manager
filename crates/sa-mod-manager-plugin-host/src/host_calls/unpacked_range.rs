//! Unpacking a part of a file for a module. The archives of some games have gigabytes that
//! are packed, and a module takes twenty times as long for them as the host.

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::inflate_flags::{TINFL_FLAG_IGNORE_ADLER32, TINFL_FLAG_PARSE_ZLIB_HEADER, TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF};
use miniz_oxide::inflate::core::{DecompressorOxide, decompress};
use sa_mod_manager_plugin_contract::host_files;
use wasmi::{Caller, Extern};

use super::{read_contained_range, read_file_error_code};
use crate::SandboxHost;

/// Unpack a zlib stream into `out`, as much of it as goes in there. How many bytes that is;
/// `None` for one that is damaged or ends too early.
fn unpack(packed: &[u8], out: &mut [u8]) -> Option<usize>
{
    // The sum at the end is not looked at: often only the beginning is wanted.
    let flags = TINFL_FLAG_PARSE_ZLIB_HEADER | TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF | TINFL_FLAG_IGNORE_ADLER32;
    let (status, _, written) = decompress(&mut DecompressorOxide::new(), packed, out, 0, flags);
    return matches!(status, TINFLStatus::Done | TINFLStatus::HasMoreOutput).then_some(written);
}

pub(super) fn host_read_unpacked_range(mut caller: Caller<'_, SandboxHost>, path_ptr: i32, path_len: i32, offset: i64, length: i64, out_ptr: i32, out_cap: i32) -> i32
{
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else
    {
        return host_files::UNAVAILABLE;
    };
    let place = |start: i32, length: i32| {
        let start = usize::try_from(start).ok()?;
        return Some(start..start.checked_add(usize::try_from(length).ok()?)?);
    };
    let path = place(path_ptr, path_len).and_then(|place| return memory.data(&caller).get(place)).and_then(|text| return std::str::from_utf8(text).ok());
    let Some(path) = path.map(str::to_string) else
    {
        return host_files::DENIED;
    };
    let Some(length) = usize::try_from(length).ok().filter(|_| return offset >= 0) else
    {
        return host_files::INVALID_RANGE;
    };
    let packed = match read_contained_range(&caller.data().folder, &path, offset, length)
    {
        Ok(packed) => packed,
        Err(reason) => return read_file_error_code(reason),
    };
    let Some(out) = place(out_ptr, out_cap).and_then(|place| return memory.data_mut(&mut caller).get_mut(place)) else
    {
        return host_files::UNAVAILABLE;
    };
    return match unpack(&packed, out)
    {
        Some(written) => i32::try_from(written).unwrap_or(host_files::TOO_LARGE),
        None => host_files::DAMAGED,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use miniz_oxide::deflate::compress_to_vec_zlib;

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
}
