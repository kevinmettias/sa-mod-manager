//! Programs that run on this computer, opened through Windows.

pub mod keys;
mod regions;
pub mod pause;
mod threads;
pub mod trace;
pub mod used_places;
pub mod watch;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::space::{Module, Region, Space};
use sa_mod_manager_machine_code::Width;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::{FlushInstructionCache, ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32,
};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAllocEx, VirtualFreeEx, VirtualProtectEx,
};
use windows_sys::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_UNKNOWN;
use windows_sys::Win32::System::Threading::{
    IsWow64Process2, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};

/// What a program is opened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access
{
    /// Nothing can be changed through it, whatever is asked for later.
    Read,
    Change,
}

/// A handle of the system that is closed once.
#[derive(Debug)]
struct Owned(HANDLE);

// SAFETY: a handle of the system is a number that any thread of the program may use.
unsafe impl Send for Owned {}
// SAFETY: as above; the system itself orders what several threads ask of one handle.
unsafe impl Sync for Owned {}

impl Drop for Owned
{
    fn drop(&mut self)
    {
        // SAFETY: the handle came from the system and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// The memory of a program that runs, for as long as this is kept.
#[derive(Debug)]
pub struct RunningProgram
{
    handle: Owned,
    process_id: u32,
    access: Access,
    width: Width,
    modules: Vec<Module>,
}

fn pointer(at: u64) -> *mut c_void
{
    return std::ptr::without_provenance_mut(usize::try_from(at).unwrap_or(usize::MAX));
}

/// The text of a row of wide characters that ends with nothing.
fn text_of(wide: &[u16]) -> String
{
    let end = wide.iter().position(|unit| return *unit == 0).unwrap_or(wide.len());
    return String::from_utf16_lossy(wide.get(..end).unwrap_or_default());
}

fn size_of_struct<Struct>() -> u32
{
    return u32::try_from(std::mem::size_of::<Struct>()).unwrap_or(0);
}

fn modules_of(process_id: u32) -> Vec<Module>
{
    // SAFETY: takes plain numbers.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, process_id) };
    if snapshot == INVALID_HANDLE_VALUE
    {
        return Vec::new();
    }
    let snapshot = Owned(snapshot);
    let mut modules: Vec<Module> = Vec::new();
    let mut entry = MODULEENTRY32W { dwSize: size_of_struct::<MODULEENTRY32W>(), ..MODULEENTRY32W::default() };
    // SAFETY: the snapshot is valid, and the entry says how large it is.
    let mut is_there = unsafe { Module32FirstW(snapshot.0, &raw mut entry) } != 0;
    while is_there
    {
        modules.push(Module {
            name: text_of(&entry.szModule),
            path: text_of(&entry.szExePath),
            base: u64::try_from(entry.modBaseAddr.addr()).unwrap_or(0),
            size: u64::from(entry.modBaseSize),
        });
        // SAFETY: as above.
        is_there = unsafe { Module32NextW(snapshot.0, &raw mut entry) } != 0;
    }
    // A program of 32 bits is in the list of both kinds, and is one all the same.
    let mut seen = std::collections::HashSet::new();
    modules.retain(|module| return seen.insert(module.base));
    return modules;
}

fn width_of(handle: HANDLE) -> Width
{
    let (mut own, mut native) = (IMAGE_FILE_MACHINE_UNKNOWN, IMAGE_FILE_MACHINE_UNKNOWN);
    // SAFETY: both numbers are ours to be written.
    let is_told = unsafe { IsWow64Process2(handle, &raw mut own, &raw mut native) } != 0;
    // It names a machine only for a program that is not of the machine itself.
    return if is_told && own != IMAGE_FILE_MACHINE_UNKNOWN { Width::Bits32 } else { Width::Bits64 };
}

impl RunningProgram
{
    /// # Errors
    /// When there is no such program, or Windows does not let this one look into it.
    pub fn open(process_id: u32, access: Access) -> Result<Self, String>
    {
        let looking = PROCESS_QUERY_INFORMATION | PROCESS_VM_READ;
        let rights = if access == Access::Change { looking | PROCESS_VM_WRITE | PROCESS_VM_OPERATION } else { looking };
        // SAFETY: takes plain numbers; the handle is null when the system refuses.
        let handle = unsafe { OpenProcess(rights, 0, process_id) };
        if handle.is_null()
        {
            // SAFETY: takes nothing.
            let is_denied = unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
            return Err(if is_denied
            {
                format!("Windows does not let the manager into program {process_id}; if the game runs as administrator, the manager has to as well")
            }
            else
            {
                format!("no program with the number {process_id} runs")
            });
        }
        let handle = Owned(handle);
        let modules = modules_of(process_id);
        if modules.is_empty()
        {
            return Err(format!("program {process_id} is still starting, or already ending"));
        }
        return Ok(Self { width: width_of(handle.0), handle, process_id, access, modules });
    }

    #[must_use]
    pub fn process_id(&self) -> u32
    {
        return self.process_id;
    }

    /// Ask again which libraries the program has. Some come only when a level is loaded.
    pub fn refresh_modules(&mut self)
    {
        let modules = modules_of(self.process_id);
        if !modules.is_empty()
        {
            self.modules = modules;
        }
    }

    fn write_plainly(&self, at: u64, bytes: &[u8]) -> bool
    {
        let mut written = 0;
        // SAFETY: `bytes` is ours and as long as said. The address is one of the other
        // program, which the system checks; it is never followed in this one.
        let is_written = unsafe { WriteProcessMemory(self.handle.0, pointer(at), bytes.as_ptr().cast(), bytes.len(), &raw mut written) };
        return is_written != 0 && written == bytes.len();
    }

    fn protect(&self, at: u64, size: usize, protection: u32) -> Option<u32>
    {
        let mut before = 0;
        // SAFETY: the address belongs to the other program, and `before` is ours to be written.
        let is_done = unsafe { VirtualProtectEx(self.handle.0, pointer(at), size, protection, &raw mut before) };
        return (is_done != 0).then_some(before);
    }
}

impl Space for RunningProgram
{
    fn width(&self) -> Width
    {
        return self.width;
    }

    fn modules(&self) -> &[Module]
    {
        return &self.modules;
    }

    fn regions(&self) -> Vec<Region>
    {
        return regions::of(self.handle.0, self.end());
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        let mut read = 0;
        // SAFETY: `into` is ours and as long as said. The address is one of the other
        // program, which the system checks; it is never followed in this one.
        let is_read = unsafe { ReadProcessMemory(self.handle.0, pointer(at), into.as_mut_ptr().cast(), into.len(), &raw mut read) };
        return is_read != 0 && read == into.len();
    }

    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), String>
    {
        if self.access == Access::Read
        {
            return Err("the program was opened to look at it, and nothing in it can be changed".to_string());
        }
        // Code and constants are protected against the program itself too, so that is lifted for a moment.
        let is_written = self.write_plainly(at, bytes) || self.protect(at, bytes.len(), PAGE_EXECUTE_READWRITE).is_some_and(|before| {
            let is_written = self.write_plainly(at, bytes);
            self.protect(at, bytes.len(), before);
            return is_written;
        });
        if !is_written
        {
            return Err(format!("nothing can be written at {}", self.name_of(at)));
        }
        // SAFETY: the address belongs to the other program and is not followed.
        unsafe { FlushInstructionCache(self.handle.0, pointer(at), bytes.len()) };
        return Ok(());
    }

    fn reserve(&self, near: Option<u64>, size: usize) -> Result<u64, String>
    {
        if self.access == Access::Read
        {
            return Err("the program was opened to look at it, and nothing in it can be changed".to_string());
        }
        let take = |at: u64| {
            // SAFETY: the system chooses or checks the address, which belongs to the other program.
            let taken = unsafe { VirtualAllocEx(self.handle.0, pointer(at), size, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) };
            return u64::try_from(taken.addr()).ok().filter(|taken| return *taken != 0);
        };
        // In a program of 32 bits every jump reaches everything.
        let near = near.filter(|_| return self.width == Width::Bits64);
        let taken = match near
        {
            Some(near) => regions::free_near(self.handle.0, near, size).into_iter().find_map(take),
            None => take(0),
        };
        return taken.ok_or_else(|| return format!("the program has no room for {size} bytes more"));
    }

    fn release(&self, at: u64) -> Result<(), String>
    {
        // SAFETY: the address belongs to the other program; the system refuses one that was not reserved.
        let is_released = unsafe { VirtualFreeEx(self.handle.0, pointer(at), 0, MEM_RELEASE) } != 0;
        return if is_released { Ok(()) } else { Err(format!("nothing was reserved at {at:#x}")) };
    }
}
