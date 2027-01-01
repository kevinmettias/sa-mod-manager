//! What a game package's plugin module and the mod manager agree on.
//!
//! A package that answers in code brings a WebAssembly 1.0 module. The host
//! runs it in a sandbox and speaks to it as described here. Both sides use the
//! names in this crate, so neither can drift from the other, and a module for a
//! game the host has never heard of has the same means as the bundled ones.
//!
//! # A module
//!
//! It exports, by the names in [`module_exports`]:
//! - `memory`: its linear memory;
//! - `alloc(len: i32) -> i32`: at least `len` bytes of it for the host to write
//!   the request into;
//! - `run(input_ptr: i32, input_len: i32) -> i64`: read a UTF-8 JSON request and
//!   return `(output_ptr << 32) | output_len` ([`pack_range`]) of a UTF-8 JSON
//!   answer in the same memory;
//! - optionally `failure() -> i64`: the packed place of a UTF-8 message saying
//!   why the module gave up. It is called only after `alloc` or `run` trapped.
//!
//! It may import the read-only file calls in [`host_files`]. There are no calls
//! that write, start a process or reach the network: a module proposes, and the
//! host checks and carries out.
//!
//! # A request
//!
//! A JSON object with the fields in [`request`]: the contract version, the
//! operation, the id of the plugin or codec that is asked, and the fields of
//! the operation. An answer with [`request::ERROR`] is a refusal with a reason.
//!
//! # Versions
//!
//! [`MODULE_CONTRACT`] is what a module is written against, and
//! [`PACKAGE_CONTRACT`] what the package's data files are written against. See
//! [`ContractVersion::accepts`] for which older ones still work.

mod operations;
mod version;

pub use operations::{CodecOperation, OperationOwner, PluginOperation};
pub use version::{ContractVersion, MODULE_CONTRACT, PACKAGE_CONTRACT};

/// The names a module exports.
pub mod module_exports
{
    pub const MEMORY: &str = "memory";
    pub const ALLOCATE: &str = "alloc";
    pub const RUN: &str = "run";
    pub const FAILURE: &str = "failure";
}

/// The fields every request carries, and the one a refusal answers with.
pub mod request
{
    pub const CONTRACT: &str = "contract";
    pub const OPERATION: &str = "operation";
    /// The plugin asked, for a [`super::PluginOperation`].
    pub const PLUGIN_ID: &str = "plugin_id";
    /// The codec asked, for a [`super::CodecOperation`]. A module that answers
    /// for a family of ids sees here which one is meant.
    pub const CODEC_ID: &str = "codec_id";
    /// Why the module refuses, in place of an answer.
    pub const ERROR: &str = "error";
}

/// The names in the `loader` object of a `loader_config` request: what the
/// package declares about its priority loader. The module that reads the
/// loader's config holds no copy of these values.
pub mod loader
{
    pub const LOADER: &str = "loader";
    /// The priority of a folder the config gives none.
    pub const DEFAULT_PRIORITY: &str = "default_priority";
    /// The highest priority while the config sets no other.
    pub const PRIORITY_LIMIT: &str = "priority_limit";
    /// The profile in use while the config names none; null for a loader
    /// without profiles, as is the next one.
    pub const DEFAULT_PROFILE: &str = "default_profile";
    /// How the names of the manager's own profiles begin.
    pub const MANAGED_PREFIX: &str = "managed_prefix";
}

/// The calls a module may import to read the game folder.
///
/// Every path is relative to the folder the host opened for the operation, and
/// one that leaves it is denied. A negative result is one of the codes here.
pub mod host_files
{
    /// The import module all of the calls belong to.
    pub const MODULE: &str = "host";
    /// `(path_ptr: i32, path_len: i32, out_ptr: i32, out_cap: i32) -> i32`:
    /// the bytes of a file of at most [`MAX_FILE_BYTES`], and how many.
    pub const READ_FILE: &str = "read_file";
    /// `(path_ptr: i32, path_len: i32) -> i64`: the length of a file.
    pub const FILE_SIZE: &str = "file_size";
    /// `(path_ptr: i32, path_len: i32, offset: i64, out_ptr: i32, out_cap: i32)
    /// -> i32`: at most `out_cap` bytes from `offset`, and how many.
    pub const READ_FILE_RANGE: &str = "read_file_range";
    /// `(path_ptr: i32, path_len: i32, offset: i64, length: i64, out_ptr: i32,
    /// out_cap: i32) -> i32`: unpacks the zlib stream that lies in the `length` bytes
    /// from `offset`; at most `out_cap` bytes of what comes out, and how many.
    pub const READ_UNPACKED_RANGE: &str = "read_unpacked_range";
    /// `(path_ptr: i32, path_len: i32, offset: i64, length: i64, skip: i64, out_ptr: i32,
    /// out_cap: i32) -> i32`: unpacks the LZ4 block that is the `length` bytes from
    /// `offset`; at most `out_cap` bytes of what it holds from `skip` on, and how many.
    pub const READ_LZ4_RANGE: &str = "read_lz4_range";
    /// `(path_ptr: i32, path_len: i32, out_ptr: i32, out_cap: i32) -> i32`: a
    /// JSON array of `{"name": string, "dir": bool}`; `"."` is the folder itself.
    pub const LIST_DIRECTORY: &str = "list_directory";
    /// `(path_ptr: i32, path_len: i32, out_ptr: i32, out_cap: i32) -> i32`: the
    /// `sha256:<hex>` digest of a file.
    pub const SHA256_FILE: &str = "sha256_file";
    /// `(path_ptr: i32, path_len: i32, start: i64, end: i64, fingerprint_ptr:
    /// i32, step: i32) -> i64`: the offset of the first `step`-aligned 32-byte
    /// window in the range whose SHA-256 is the 32-byte fingerprint.
    pub const FIND_SHA256_WINDOW: &str = "find_sha256_window";
    /// The arguments of READ_LZ4_RANGE for one complete raw DEFLATE
    /// stream. The input length is an upper bound that may include padding.
    /// Returns how many bytes there are from `skip` on, and copies as many
    /// of them as there is room for.
    pub const READ_DEFLATE_RANGE: &str = "read_deflate_range";
    /// Every call, for a check of what a module imports.
    /// `(number, offset, out_ptr, out_cap) -> i32`: bytes of a survey that the module made for
    /// the answer it is asked for now. Returns how many there are from `offset` on, and copies
    /// as many of them as there is room for.
    pub const READ_SURVEY: &str = "read_survey";
    pub const ALL: [&str; 10] =
        [READ_FILE, FILE_SIZE, READ_FILE_RANGE, READ_UNPACKED_RANGE, READ_DEFLATE_RANGE, READ_LZ4_RANGE, LIST_DIRECTORY, SHA256_FILE, FIND_SHA256_WINDOW, READ_SURVEY];

    /// There is no such file or folder.
    pub const NOT_FOUND: i32 = -1;
    /// The path leaves the folder, or cannot be a path in it.
    pub const DENIED: i32 = -2;
    /// The file is larger than the call hands out.
    pub const TOO_LARGE: i32 = -3;
    /// The answer does not fit in `out_cap`: ask again with more room.
    pub const BUFFER_TOO_SMALL: i32 = -4;
    /// The file is there and cannot be read.
    pub const UNAVAILABLE: i32 = -5;
    /// The range lies outside the file.
    pub const INVALID_RANGE: i32 = -6;
    /// What lies there is not packed as it should be.
    pub const DAMAGED: i32 = -7;

    /// Largest file [`READ_FILE`] hands out; read a larger one in ranges.
    pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
    /// Largest range [`FIND_SHA256_WINDOW`] searches.
    pub const MAX_WINDOW_SCAN_BYTES: u64 = 512 * 1024 * 1024;
}

/// Largest module file the host loads.
pub const MAX_MODULE_BYTES: u64 = 32 * 1024 * 1024;
/// Longest message taken from a module's `failure`.
pub const MAX_FAILURE_BYTES: usize = 4096;
/// The eight bytes every WebAssembly 1.0 module starts with: `\0asm`, version 1.
pub const MODULE_HEADER: [u8; 8] = *b"\0asm\x01\0\0\0";

/// A place in a module's memory as one number: the pointer in the high half,
/// the length in the low half.
#[must_use]
pub fn pack_range(pointer: u32, length: u32) -> i64
{
    return ((u64::from(pointer) << 32) | u64::from(length)).cast_signed();
}

/// The place [`pack_range`] packed.
#[must_use]
pub fn unpack_range(packed: i64) -> (u32, u32)
{
    let [a, b, c, d, e, f, g, h] = packed.to_be_bytes();
    return (u32::from_be_bytes([a, b, c, d]), u32::from_be_bytes([e, f, g, h]));
}

/// Bytes as lowercase hexadecimal text, the form they have in a request.
#[must_use]
pub fn encode_hex(bytes: &[u8]) -> String
{
    const DIGITS: [char; 16] =
        ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f'];
    let mut text = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes
    {
        text.extend(DIGITS.get(usize::from(byte >> 4)));
        text.extend(DIGITS.get(usize::from(byte & 0x0f)));
    }
    return text;
}

/// The bytes [`encode_hex`] wrote.
///
/// # Errors
///
/// When the text is not pairs of hexadecimal digits.
pub fn decode_hex(text: &str) -> Result<Vec<u8>, String>
{
    let (pairs, odd) = text.as_bytes().as_chunks::<2>();
    if !odd.is_empty()
    {
        return Err("hex text has an odd number of digits".to_string());
    }
    return pairs
        .iter()
        .map(|[high, low]| {
            return match (hex_value(*high), hex_value(*low))
            {
                (Some(high), Some(low)) => Ok(high << 4 | low),
                _ => Err("hex text has a character that is not a hexadecimal digit".to_string()),
            };
        })
        .collect();
}

fn hex_value(digit: u8) -> Option<u8>
{
    return char::from(digit).to_digit(16).and_then(|value| return u8::try_from(value).ok());
}

#[cfg(test)]
mod tests;
