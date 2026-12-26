//! What a package's plugin module is made of.
//!
//! A package that answers in code brings one WebAssembly module, built from its
//! own crate under `crates/package-modules`. That crate names the operations and
//! codecs of its game and hands them to [`export_plugin`]; this library holds
//! what every such module needs: the entry points, the contained files, and the
//! protocols several games speak. Nothing here names a game.
//!
//! The host allocates request bytes through `alloc`, calls `run(ptr, len)` and
//! reads the returned `(output_ptr << 32) | output_len` JSON response from the
//! module's exported memory. When an operation cannot answer, the module traps
//! and `failure` returns why.

use serde_json::Value;

pub mod answers;
pub mod archive_format;
pub mod failure;
pub mod host_files;
#[cfg(feature = "rage")]
pub mod rage;
pub mod request;
#[cfg(feature = "volition")]
pub mod volition;

/// The game folder the host opened, for the format readers.
pub struct GameFolder;

/// Export the module's entry points, answering every request with `$answer`, a
/// `fn(&serde_json::Value) -> serde_json::Value`.
#[macro_export]
macro_rules! export_plugin
{
    ($answer:path) => {
        #[allow(unsafe_code)]
        #[unsafe(no_mangle)]
        pub extern "C" fn alloc(len: i32) -> i32
        {
            return $crate::allocate(len);
        }

        #[allow(unsafe_code)]
        #[unsafe(no_mangle)]
        pub extern "C" fn run(input_ptr: i32, input_len: i32) -> i64
        {
            return $crate::answer_request(input_ptr, input_len, $answer);
        }

        #[allow(unsafe_code)]
        #[unsafe(no_mangle)]
        pub extern "C" fn failure() -> i64
        {
            return $crate::recorded_failure();
        }
    };
}

/// Room for the host to write a request into.
#[must_use]
pub fn allocate(len: i32) -> i32
{
    let Ok(length) = usize::try_from(len) else
    {
        return 0;
    };
    let mut buffer: Vec<u8> = Vec::with_capacity(length);
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    return ptr as usize as i32;
}

/// Read the request the host wrote, answer it, and leave the answer in memory.
#[allow(unsafe_code)]
#[must_use]
pub fn answer_request(input_ptr: i32, input_len: i32, answer: fn(&Value) -> Value) -> i64
{
    failure::report_panics();
    let (Ok(start), Ok(length)) = (usize::try_from(input_ptr), usize::try_from(input_len)) else
    {
        failure::refuse("the request lies outside the module's memory");
    };
    let input = unsafe
    {
        std::slice::from_raw_parts(start as *const u8, length)
    };
    let request = serde_json::from_slice::<Value>(input)
        .unwrap_or_else(|reason| failure::refuse(format!("the request is not JSON: {reason}")));
    return answers::leak_to_host(answer(&request).to_string().into_bytes());
}

/// Why the last request trapped.
#[must_use]
pub fn recorded_failure() -> i64
{
    return failure::take();
}
