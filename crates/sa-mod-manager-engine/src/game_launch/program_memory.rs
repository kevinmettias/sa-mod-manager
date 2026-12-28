//! The memory of the running game, to read where the player is. It is opened for reading
//! alone, so nothing here can change the game.

use std::path::Path;
use crate::capabilities::world_map::ProgramMemory;

/// A running program whose memory can be read until this is dropped.
pub struct RunningGame
{
    #[cfg(windows)]
    memory: windows::OpenMemory,
}

impl RunningGame
{
    /// The programs of the game in this folder that run and let themselves be read: the
    /// game, and a launcher that waits for it.
    #[must_use]
    pub fn all_of(game_root: &Path) -> Vec<Self>
    {
        #[cfg(windows)]
        {
            let running = super::running_install_programs(game_root).into_iter();
            return running.filter_map(windows::OpenMemory::of).map(|memory| return Self { memory }).collect();
        }
        #[cfg(not(windows))]
        {
            let _ = game_root;
            return Vec::new();
        }
    }
}

impl ProgramMemory for RunningGame
{
    fn base(&self) -> u64
    {
        #[cfg(windows)]
        return self.memory.base();
        #[cfg(not(windows))]
        return 0;
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        #[cfg(windows)]
        return self.memory.read(at, into);
        #[cfg(not(windows))]
        {
            let _ = (at, into);
            return false;
        }
    }
}

#[cfg(windows)]
mod windows
{
    use std::os::raw::c_void;

    type Handle = *mut c_void;

    const READ_MEMORY: u32 = 0x0010;
    const LIST_MODULES: u32 = 0x0008;
    /// The modules of a 32-bit program too, which these games are.
    const LIST_MODULES_32: u32 = 0x0010;
    const NO_HANDLE: isize = -1;

    /// kernel32 `MODULEENTRY32W`.
    // the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
    #[repr(C)]
    struct ModuleEntry
    {
        size: u32,
        module_id: u32,
        process_id: u32,
        usage: [u32; 2],
        base: *mut u8,
        base_size: u32,
        module: Handle,
        name: [u16; 256],
        path: [u16; 260],
    }

    unsafe extern "system" {
        fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> Handle;
        fn CloseHandle(object: Handle) -> i32;
        fn ReadProcessMemory(program: Handle, at: *const c_void, into: *mut c_void, length: usize, read: *mut usize) -> i32;
        fn CreateToolhelp32Snapshot(what: u32, process_id: u32) -> Handle;
        fn Module32FirstW(snapshot: Handle, entry: *mut ModuleEntry) -> i32;
    }

    pub(super) struct OpenMemory
    {
        program: Handle,
        base: u64,
    }

    // SAFETY: a handle of the system is a number that any thread of the program may use.
    unsafe impl Send for OpenMemory {}

    impl OpenMemory
    {
        pub(super) fn of(process_id: u32) -> Option<Self>
        {
            let base = base_of(process_id)?;
            // SAFETY: takes plain numbers; the handle is null when the system refuses.
            let program = unsafe { OpenProcess(READ_MEMORY, 0, process_id) };
            return (!program.is_null()).then_some(Self { program, base });
        }

        pub(super) fn base(&self) -> u64
        {
            return self.base;
        }

        pub(super) fn read(&self, at: u64, into: &mut [u8]) -> bool
        {
            let Ok(at) = usize::try_from(at) else
            {
                return false;
            };
            let mut read = 0;
            // SAFETY: `into` is ours and as long as said. The address is one of the other
            // program, which the system checks; it is never followed in this one.
            let is_read = unsafe {
                ReadProcessMemory(self.program, std::ptr::without_provenance(at), into.as_mut_ptr().cast(), into.len(), &mut read)
            };
            return is_read != 0 && read == into.len();
        }
    }

    impl Drop for OpenMemory
    {
        fn drop(&mut self)
        {
            // SAFETY: the handle came from `OpenProcess` and is closed once.
            unsafe { CloseHandle(self.program) };
        }
    }

    /// Where the program itself lies: the system lists it before its libraries.
    fn base_of(process_id: u32) -> Option<u64>
    {
        // SAFETY: takes plain numbers.
        let snapshot = unsafe { CreateToolhelp32Snapshot(LIST_MODULES | LIST_MODULES_32, process_id) };
        if snapshot.is_null() || snapshot.addr().cast_signed() == NO_HANDLE
        {
            return None;
        }
        let mut entry = ModuleEntry {
            size: u32::try_from(std::mem::size_of::<ModuleEntry>()).unwrap_or(0),
            module_id: 0,
            process_id: 0,
            usage: [0; 2],
            base: std::ptr::null_mut(),
            base_size: 0,
            module: std::ptr::null_mut(),
            name: [0; 256],
            path: [0; 260],
        };
        // SAFETY: the snapshot is valid, and the entry says how large it is.
        let is_found = unsafe { Module32FirstW(snapshot, &mut entry) } != 0;
        // SAFETY: the handle came from the snapshot above and is closed once.
        unsafe { CloseHandle(snapshot) };
        return is_found.then_some(entry.base).and_then(|base| return u64::try_from(base.addr()).ok());
    }

    #[cfg(test)]
    mod tests
    {
        use super::*;

        #[test]
        fn a_program_can_be_read_where_it_has_something_and_nowhere_else()
        {
            let memory = OpenMemory::of(std::process::id()).expect("a program can read itself");
            let mut start = [0; 2];
            assert!(memory.read(memory.base(), &mut start));
            assert_eq!(&start, b"MZ", "every program begins so");
            let known = [7_u8, 11, 13];
            let mut found = [0; 3];
            let at = u64::try_from(known.as_ptr().addr()).expect("an address");
            assert!(memory.read(at, &mut found));
            assert_eq!(found, known);
            assert!(!memory.read(1, &mut found), "nothing is there");
        }

        #[test]
        fn a_program_that_does_not_run_is_not_opened()
        {
            assert!(OpenMemory::of(0xFFFF_FFF0).is_none());
        }
    }
}
