//! The map of a program's memory.

use super::pointer;
use crate::space::Region;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_FREE, MEM_MAPPED, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY,
    PAGE_GUARD, PAGE_NOACCESS, PAGE_READWRITE, PAGE_WRITECOPY, VirtualQueryEx,
};

/// Memory is given out in steps of this.
const STEP: u64 = 0x1_0000;
/// As far as a jump of four bytes reaches, with some room.
const REACH: u64 = 0x7000_0000;

fn at_place(program: HANDLE, at: u64) -> Option<(u64, u64, MEMORY_BASIC_INFORMATION)>
{
    let mut found = MEMORY_BASIC_INFORMATION::default();
    let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
    // SAFETY: `found` is ours and as large as said; the address is not followed.
    let told = unsafe { VirtualQueryEx(program, pointer(at), &raw mut found, size) };
    let start = u64::try_from(found.BaseAddress.addr()).ok()?;
    let length = u64::try_from(found.RegionSize).ok()?;
    return (told != 0 && length > 0).then_some((start, length, found));
}

/// Everything up to `end` that can be read.
pub(super) fn of(program: HANDLE, end: u64) -> Vec<Region>
{
    let mut regions = Vec::new();
    let mut at = 0_u64;
    while at < end
    {
        let Some((start, size, found)) = at_place(program, at) else
        {
            break;
        };
        let has = |kinds: &[u32]| return kinds.iter().any(|kind| return found.Protect & kind != 0);
        if found.State == MEM_COMMIT && !has(&[PAGE_GUARD, PAGE_NOACCESS])
        {
            regions.push(Region {
                at: start,
                size,
                is_writable: has(&[PAGE_READWRITE, PAGE_WRITECOPY, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY]),
                is_executable: has(&[PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY]),
                is_mapped: found.Type == MEM_MAPPED,
            });
        }
        at = start.saturating_add(size);
    }
    return regions;
}

/// Places with room for `size` bytes that a jump from `near` reaches, the nearest first.
pub(super) fn free_near(program: HANDLE, near: u64, size: usize) -> Vec<u64>
{
    let size = u64::try_from(size).unwrap_or(u64::MAX);
    let mut places = Vec::new();
    let mut at = near.saturating_sub(REACH).max(STEP);
    while at < near.saturating_add(REACH)
    {
        let Some((start, length, found)) = at_place(program, at) else
        {
            break;
        };
        let end = start.saturating_add(length);
        let first = start.max(at).next_multiple_of(STEP);
        if found.State == MEM_FREE && first.saturating_add(size) <= end
        {
            // The end of a gap before the place is nearer to it than its beginning.
            let latest = end.saturating_sub(size);
            let last = latest.saturating_sub(latest % STEP);
            places.push(if last < near { last.max(first) } else { first });
        }
        at = end;
    }
    places.retain(|place| return place.abs_diff(near) < REACH);
    places.sort_by_key(|place| return place.abs_diff(near));
    return places;
}
