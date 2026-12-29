//! How much memory a program can still ask for. One that asks for more is ended by Windows on
//! the spot, so what reads very much looks first.

/// The bytes that this program can still have, of main memory and page file together. `None`
/// where nobody can tell.
#[cfg(windows)]
#[must_use]
pub fn free_memory() -> Option<u64>
{
    #[repr(C)]
    struct MemoryStatus
    {
        length: u32,
        load: u32,
        total_physical: u64,
        free_physical: u64,
        total_commit: u64,
        free_commit: u64,
        total_virtual: u64,
        free_virtual: u64,
        free_extended: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
    }

    let mut status = MemoryStatus {
        length: u32::try_from(size_of::<MemoryStatus>()).ok()?,
        load: 0,
        total_physical: 0,
        free_physical: 0,
        total_commit: 0,
        free_commit: 0,
        total_virtual: 0,
        free_virtual: 0,
        free_extended: 0,
    };
    // SAFETY: the structure is as Windows defines it, says its own size, and lives until the
    // call is over.
    let is_told = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
    return is_told.then_some(status.free_commit);
}

#[cfg(not(windows))]
#[must_use]
pub fn free_memory() -> Option<u64>
{
    return None;
}

#[cfg(all(test, windows))]
mod tests
{
    #[test]
    fn windows_tells_how_much_is_free()
    {
        let free = super::free_memory().expect("Windows tells it");
        assert!(free > 1 << 20, "a test runs, so there is some: {free}");
    }
}
