//! A program that is not there, for the tests: a few stretches of memory that can be
//! read and written.

use crate::space::{Module, Region, Space};
use sa_mod_manager_machine_code::Width;
use std::sync::Mutex;

pub(crate) struct MadeUp
{
    width: Width,
    modules: Vec<Module>,
    stretches: Mutex<Vec<(u64, Vec<u8>)>>,
}

/// Where memory is given out from.
const FREE: u64 = 0x0900_0000;

impl MadeUp
{
    /// `game.exe` at 0x400000 with 0x1000 bytes, and a heap of 0x4000 at 0x1000000.
    pub(crate) fn game(width: Width) -> Self
    {
        let module = Module { name: "game.exe".to_string(), path: "C:/game/game.exe".to_string(), base: 0x40_0000, size: 0x1000 };
        let stretches = vec![(0x40_0000, vec![0; 0x1000]), (0x100_0000, vec![0; 0x4000])];
        return Self { width, modules: vec![module], stretches: Mutex::new(stretches) };
    }

    pub(crate) fn put(&self, at: u64, bytes: &[u8])
    {
        self.write(at, bytes).expect("memory is there");
    }

    pub(crate) fn stretch_count(&self) -> usize
    {
        return self.stretches.lock().expect("not poisoned").len();
    }

    fn with<Answer>(&self, at: u64, length: usize, act: impl FnOnce(&mut [u8]) -> Answer) -> Option<Answer>
    {
        let mut stretches = self.stretches.lock().expect("not poisoned");
        for (start, bytes) in stretches.iter_mut()
        {
            let from = at.checked_sub(*start).and_then(|from| return usize::try_from(from).ok());
            if let Some(found) = from.and_then(|from| return bytes.get_mut(from..from.checked_add(length)?))
            {
                return Some(act(found));
            }
        }
        return None;
    }
}

impl Space for MadeUp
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
        let stretches = self.stretches.lock().expect("not poisoned");
        let region = |(at, bytes): &(u64, Vec<u8>)| {
            let size = u64::try_from(bytes.len()).expect("small");
            return Region { at: *at, size, is_writable: true, is_executable: *at < 0x100_0000, is_mapped: false };
        };
        return stretches.iter().map(region).collect();
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        return self.with(at, into.len(), |found| into.copy_from_slice(found)).is_some();
    }

    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), String>
    {
        return self.with(at, bytes.len(), |found| found.copy_from_slice(bytes)).ok_or_else(|| return format!("nothing is at {at:#x}"));
    }

    fn reserve(&self, _near: Option<u64>, size: usize) -> Result<u64, String>
    {
        let mut stretches = self.stretches.lock().expect("not poisoned");
        let last = stretches.iter().map(|(at, bytes)| return at.saturating_add(u64::try_from(bytes.len()).unwrap_or(0))).max().unwrap_or(0);
        let at = last.max(FREE).next_multiple_of(0x1_0000);
        stretches.push((at, vec![0; size]));
        return Ok(at);
    }

    fn release(&self, at: u64) -> Result<(), String>
    {
        let mut stretches = self.stretches.lock().expect("not poisoned");
        let before = stretches.len();
        stretches.retain(|(start, _)| return *start != at);
        return if stretches.len() < before { Ok(()) } else { Err(format!("nothing was reserved at {at:#x}")) };
    }
}
