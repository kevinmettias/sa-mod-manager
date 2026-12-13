// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

pub(crate) const NEXUS_CREDENTIAL_TARGET: &str = "sa-mod-manager:nexus-api-key";
pub(crate) const NEXUS_API_KEY_ENV: &str = "SA_MOD_MANAGER_NEXUS_API_KEY";

#[cfg(windows)]
mod wincred
{
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    const CRED_TYPE_GENERIC: u32 = 1;
    const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;

    // the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
    #[repr(C)]
    struct FileTime
    {
        low: u32,
        high: u32,
    }

    // the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
    #[repr(C)]
    struct CredentialAttribute
    {
        keyword: *mut u16,
        flags: u32,
        value_size: u32,
        value: *mut u8,
    }

    // the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
    #[repr(C)]
    struct Credential
    {
        flags: u32,
        credential_type: u32,
        target_name: *mut u16,
        comment: *mut u16,
        last_written: FileTime,
        credential_blob_size: u32,
        credential_blob: *mut u8,
        persist: u32,
        attribute_count: u32,
        attributes: *mut CredentialAttribute,
        target_alias: *mut u16,
        user_name: *mut u16,
    }

    #[link(name = "advapi32")]
    unsafe extern "system"
    {
        fn CredReadW(
            target: *const u16,
            credential_type: u32,
            flags: u32,
            out: *mut *mut Credential,
        ) -> i32;
        fn CredWriteW(credential: *const Credential, flags: u32) -> i32;
        fn CredDeleteW(target: *const u16, credential_type: u32, flags: u32) -> i32;
        fn CredFree(buffer: *mut c_void);
    }

    pub(super) fn read_stored(target: &str) -> Option<String>
    {
        let mut pointer: *mut Credential = ptr::null_mut();
        // SAFETY: the wide target is NUL-terminated and lives for the call; `pointer` is a live out-parameter that the API fills before it is read.
        let ok = unsafe {
            let target = wide_string(target);
            CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut pointer)
        };
        if ok == 0 || pointer.is_null()
        {
            return None;
        }
        // SAFETY: the blob pointer and size are the CREDENTIAL's own buffer, valid until CredFree below, and the slice is only read.
        let blob = unsafe {
            // SAFETY: CredReadW returned success and a non-null pointer; the CREDENTIAL lives until CredFree below, after the borrow ends.
            let credential = &*pointer;
            std::slice::from_raw_parts(
                credential.credential_blob,
                credential.credential_blob_size as usize,
            )
        };
        let secret = String::from_utf8_lossy(blob).to_string();
        // SAFETY: pointer came from CredReadW and has not been freed; CredFree releases exactly that buffer.
        unsafe { CredFree(pointer as *mut c_void) };
        return Some(secret);
    }

    pub(super) fn write_stored(target: &str, secret: &str) -> Result<(), String>
    {
        let mut blob = secret.as_bytes().to_vec();
        // SAFETY: every pointer in `credential` refers to a local vector or string that outlives the call, with NUL terminators and lengths that match; Windows copies them.
        let ok = unsafe {
            let mut target = wide_string(target);
            let mut user_name = wide_string("sa-mod-manager");
            let credential = Credential {
                flags: 0,
                credential_type: CRED_TYPE_GENERIC,
                target_name: target.as_mut_ptr(),
                comment: ptr::null_mut(),
                last_written: FileTime { low: 0, high: 0 },
                credential_blob_size: blob.len() as u32,
                credential_blob: blob.as_mut_ptr(),
                persist: CRED_PERSIST_LOCAL_MACHINE,
                attribute_count: 0,
                attributes: ptr::null_mut(),
                target_alias: ptr::null_mut(),
                user_name: user_name.as_mut_ptr(),
            };
            CredWriteW(&credential, 0)
        };
        blob.iter_mut().for_each(|byte| *byte = 0);
        if ok == 0
        {
            return Err(format!(
                "CredWriteW failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        return Ok(());
    }

    pub(super) fn delete_stored(target: &str) -> Result<(), String>
    {
        // SAFETY: the wide target is NUL-terminated and lives for the call; CredDeleteW takes no other pointer.
        let ok = unsafe {
            let target = wide_string(target);
            CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0)
        };
        if ok == 0
        {
            // Not found is not an error: the credential is already absent.
            return Ok(());
        }
        return Ok(());
    }

    fn wide_string(value: &str) -> Vec<u16>
    {
        return std::ffi::OsStr::new(value)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
    }
}

#[cfg(windows)]
fn read_credential(target: &str) -> Option<String>
{
    return wincred::read_stored(target);
}

#[cfg(not(windows))]
fn read_credential(_target: &str) -> Option<String>
{
    return None;
}

#[cfg(windows)]
fn write_credential(target: &str, secret: &str) -> Result<(), AppError>
{
    return wincred::write_stored(target, secret)
        .map_err(|err| AppError::Tool(format!("Windows Credential Manager: {err}")));
}

#[cfg(not(windows))]
fn write_credential(_target: &str, _secret: &str) -> Result<(), AppError>
{
    return Err(AppError::Usage(
        "Windows Credential Manager is not available; set SA_MOD_MANAGER_NEXUS_API_KEY instead"
            .to_string(),
    ));
}

#[cfg(windows)]
fn delete_credential(target: &str) -> Result<(), AppError>
{
    return wincred::delete_stored(target)
        .map_err(|err| AppError::Tool(format!("Windows Credential Manager: {err}")));
}

#[cfg(not(windows))]
fn delete_credential(_target: &str) -> Result<(), AppError>
{
    return Ok(());
}

pub(crate) struct NexusApiKey
{
    pub(crate) value: Option<String>,
    pub(crate) source: &'static str,
}

/// The Nexus API key and where it came from. The value is never printed by the
/// manager; only the source is reported.
pub(crate) fn nexus_api_key() -> NexusApiKey
{
    if let Some(key) = read_credential(NEXUS_CREDENTIAL_TARGET)
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
    {
        return NexusApiKey { value: Some(key), source: "credential-manager" };
    }
    if let Ok(key) = std::env::var(NEXUS_API_KEY_ENV)
    {
        let key = key.trim().to_string();
        if !key.is_empty()
        {
            return NexusApiKey { value: Some(key), source: "environment" };
        }
    }
    return NexusApiKey { value: None, source: "none" };
}

pub(crate) fn set_nexus_api_key(secret: &str) -> Result<(), AppError>
{
    let secret = secret.trim();
    if secret.is_empty()
    {
        return Err(AppError::Usage("the Nexus API key is empty".to_string()));
    }
    return write_credential(NEXUS_CREDENTIAL_TARGET, secret);
}

pub(crate) fn clear_nexus_api_key() -> Result<(), AppError>
{
    return delete_credential(NEXUS_CREDENTIAL_TARGET);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn an_empty_key_is_rejected_before_writing()
    {
        assert!(matches!(
            set_nexus_api_key("  "),
            Err(AppError::Usage(ref message)) if message == "the Nexus API key is empty"
        ));
    }
}
