//! Guest entry points for official codecs compiled to WebAssembly.
//!
//! The host allocates request bytes through `alloc`, calls `run(ptr, len)` and
//! reads the returned `(output_ptr << 32) | output_len` JSON response from the
//! module's exported memory. Files are read only through the contained host
//! imports.

use serde_json::{Value, json};

const POSITION_FILE: &str = "data/script/main.scm";
#[cfg(target_arch = "wasm32")]
const READ_FILE_BUFFER_TOO_SMALL: i32 = -4;
#[cfg(target_arch = "wasm32")]
const INITIAL_READ_CAPACITY: usize = 1024 * 1024;
#[cfg(target_arch = "wasm32")]
const MAX_READ_CAPACITY: usize = 64 * 1024 * 1024;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "host")]
unsafe extern "C"
{
    fn read_file(
        path_ptr: *const u8,
        path_len: i32,
        out_ptr: *mut u8,
        out_cap: i32,
    ) -> i32;
}

fn abort() -> !
{
    std::process::abort();
}

#[cfg(not(target_arch = "wasm32"))]
fn read_relative_file(_relative: &str) -> Option<Vec<u8>>
{
    return None;
}

#[cfg(target_arch = "wasm32")]
fn read_relative_file(relative: &str) -> Option<Vec<u8>>
{
    let path = relative.as_bytes();
    let path_len = i32::try_from(path.len()).ok()?;
    let mut capacity = INITIAL_READ_CAPACITY;
    // unbounded-loop: allow: grows geometrically and exits at MAX_READ_CAPACITY
    loop
    {
        if capacity > MAX_READ_CAPACITY
        {
            return None;
        }
        let mut buffer = vec![0u8; capacity];
        let out_cap = i32::try_from(capacity).ok()?;
        let result = unsafe
        {
            read_file(
                path.as_ptr(),
                path_len,
                buffer.as_mut_ptr(),
                out_cap,
            )
        };
        if result >= 0
        {
            let length = usize::try_from(result).ok()?;
            if length > buffer.len()
            {
                return None;
            }
            buffer.truncate(length);
            return Some(buffer);
        }
        if result == READ_FILE_BUFFER_TOO_SMALL
        {
            capacity = capacity.checked_mul(2)?;
            continue;
        }
        return None;
    }
}

fn knows_position_codec(codec_id: &str) -> bool
{
    let Some(name) = codec_id.strip_prefix("gta-sa.") else
    {
        return false;
    };
    let Some(name) = name.strip_suffix("-positions") else
    {
        return false;
    };
    return !name.is_empty();
}

#[allow(clippy::arithmetic_side_effects, unsafe_code)]
fn encode_response(response: &Value) -> i64
{
    let text = response.to_string();
    let mut bytes = text.into_bytes();
    let ptr = bytes.as_mut_ptr();
    let len = bytes.len();
    std::mem::forget(bytes);
    let ptr = ptr as usize as u32;
    let len = u32::try_from(len).unwrap_or(0);
    let packed = (u64::from(ptr) << 32) | u64::from(len);
    return packed as i64;
}

fn handle(request: &Value) -> Value
{
    let codec_id = request
        .get("codec_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let operation = request
        .get("operation")
        .and_then(Value::as_str)
        .unwrap_or_default();
    return match operation
    {
        "source_identity" =>
        {
            let identity = read_relative_file(POSITION_FILE)
                .map(|bytes| sa_mod_manager_content_identity::sha256_bytes(&bytes));
            json!({ "identity": identity })
        }
        "marker_positions" =>
        {
            if !knows_position_codec(codec_id)
            {
                abort();
            }
            json!({ "positions": [] })
        }
        _ => abort(),
    };
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: i32) -> i32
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

#[allow(clippy::arithmetic_side_effects, unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn run(input_ptr: i32, input_len: i32) -> i64
{
    let Ok(start) = usize::try_from(input_ptr) else
    {
        abort();
    };
    let Ok(length) = usize::try_from(input_len) else
    {
        abort();
    };
    let Some(end) = start.checked_add(length) else
    {
        abort();
    };
    let input = unsafe
    {
        std::slice::from_raw_parts(start as *const u8, end.saturating_sub(start))
    };
    let Ok(request) = serde_json::from_slice::<Value>(input) else
    {
        abort();
    };
    let response = handle(&request);
    return encode_response(&response);
}
