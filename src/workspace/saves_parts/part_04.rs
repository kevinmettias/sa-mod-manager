/// The folders a user's Documents can be: the one Windows reports, the
/// profile's own and OneDrive's.
struct DocumentHomes
{
    /// The Documents folder Windows reports for the user.
    known: Option<PathBuf>,
    user_profile: Option<PathBuf>,
    onedrive: Vec<PathBuf>,
}

impl DocumentHomes
{
    fn current() -> Self
    {
        return Self {
            known: known_documents_folder(),
            user_profile: env::var_os("USERPROFILE").map(PathBuf::from),
            onedrive: ["OneDrive", "OneDriveConsumer"]
                .into_iter()
                .filter_map(env::var_os)
                .map(PathBuf::from)
                .collect(),
        };
    }

    /// Every Documents folder to search, most likely first.
    fn documents(&self) -> Vec<PathBuf>
    {
        let mut folders = Vec::new();
        // The game keeps its saves under the folder Windows reports, which
        // the owner can move anywhere (its Location tab, folder redirection).
        if let Some(known) = &self.known
        {
            folders.push(known.clone());
        }
        if let Some(profile) = &self.user_profile
        {
            folders.push(profile.join("OneDrive").join("Documents"));
            folders.push(profile.join("Documents"));
        }
        for root in &self.onedrive
        {
            folders.push(root.join("Documents"));
        }
        return folders;
    }
}

/// A GUID ends in eight bytes.
#[cfg(windows)]
const GUID_TAIL_BYTES: usize = 8;

/// Win32 KNOWNFOLDERID layout: field order and padding must match the ABI.
#[cfg(windows)]
// the layout mirrors the Win32 structure the shell call reads; field order and padding must match that ABI
#[repr(C)]
struct KnownFolderId
{
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; GUID_TAIL_BYTES],
}

#[cfg(windows)]
const FOLDERID_DOCUMENTS: KnownFolderId = KnownFolderId {
    data1: 0xFDD3_9AD0,
    data2: 0x238F,
    data3: 0x46AF,
    data4: [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7],
};
/// The user's Documents folder as Windows reports it (`FOLDERID_Documents`).
#[cfg(windows)]
fn known_documents_folder() -> Option<PathBuf>
{
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;

    #[link(name = "shell32")]
    unsafe extern "system"
    {
        fn SHGetKnownFolderPath(
            folder: *const KnownFolderId,
            flags: u32,
            token: *mut c_void,
            path: *mut *mut u16,
        ) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system"
    {
        fn CoTaskMemFree(memory: *mut c_void);
    }

    let mut raw: *mut u16 = std::ptr::null_mut();
    // SAFETY: the folder id is a valid KNOWNFOLDERID, a null token names the current user, and `raw` is a live out pointer the call fills with a CoTaskMem string.
    let result = unsafe { SHGetKnownFolderPath(&FOLDERID_DOCUMENTS, 0, std::ptr::null_mut(), &mut raw) };
    let path = if result == 0 && !raw.is_null()
    {
        // SAFETY: on success `raw` points at a NUL-terminated UTF-16 string the call allocated; it is read up to its terminator before being freed below.
        let length = (0..).take_while(|&index| unsafe { *raw.add(index) } != 0).count();
        // SAFETY: `length` units before the terminator were just read through the same valid pointer.
        let units = unsafe { std::slice::from_raw_parts(raw, length) };
        Some(PathBuf::from(std::ffi::OsString::from_wide(units)))
    }
    else
    {
        None
    };
    // SAFETY: the string is freed exactly once with CoTaskMemFree, as SHGetKnownFolderPath requires whether it succeeded or not; a null pointer is accepted.
    unsafe
    {
        CoTaskMemFree(raw.cast());
    }
    return path.filter(|path| !path.as_os_str().is_empty());
}

#[cfg(not(windows))]
fn known_documents_folder() -> Option<PathBuf>
{
    return None;
}
