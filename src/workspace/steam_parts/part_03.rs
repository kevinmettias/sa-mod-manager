/// Where Windows records the Steam client: the user's `SteamPath`, then the
/// machine-wide `InstallPath` the installer writes.
#[cfg(windows)]
fn registry_steam_roots() -> Vec<PathBuf>
{
    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    return [
        (HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Valve\\Steam", "InstallPath"),
    ]
    .into_iter()
    .filter_map(|(hive, key, value)| registry_string(hive, key, value))
    .filter(|path| !path.trim().is_empty())
    .map(|path| {
        let backslashed = path.replace('/', "\\");
        return PathBuf::from(backslashed);
    })
    .collect();
}

#[cfg(not(windows))]
fn registry_steam_roots() -> Vec<PathBuf>
{
    return Vec::new();
}

/// A string value from the Windows registry, if it is set.
#[cfg(windows)]
fn registry_string(hive: isize, key: &str, value: &str) -> Option<String>
{
    use std::ffi::c_void;

    #[link(name = "advapi32")]
    unsafe extern "system"
    {
        fn RegGetValueW(
            hive: isize,
            key: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
    }

    const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    const BYTES_PER_UNIT: usize = 2;
    let wide = |text: &str| text.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let key = wide(key);
    let value = wide(value);
    let mut size: u32 = 0;
    // SAFETY: both names are NUL-terminated UTF-16 buffers that outlive the call, a null data pointer asks only for the size, and `size` is a live u32.
    let status = unsafe {
        RegGetValueW(hive, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size)
    };
    if status != 0 || size == 0
    {
        return None;
    }
    let mut buffer = vec![0u16; usize::try_from(size).ok()?.div_ceil(BYTES_PER_UNIT)];
    // SAFETY: `buffer` holds at least `size` bytes, as the call just reported, and stays alive across the call; `size` is updated to the bytes written.
    let status = unsafe {
        RegGetValueW(
            hive,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0
    {
        return None;
    }
    let length = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
    return Some(String::from_utf16_lossy(&buffer[..length]));
}
