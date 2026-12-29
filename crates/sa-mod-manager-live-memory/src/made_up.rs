//! A program that is not there, for the tests: a few stretches of memory that can be
//! read and written.

use crate::space::{Module, Region, Space};
use sa_mod_manager_machine_code::Width;
use std::sync::Mutex;

pub struct MadeUp
{
    width: Width,
    modules: Vec<Module>,
    stretches: Mutex<Vec<(u64, Vec<u8>)>>,
    /// Where code was loaded to, besides everything before the heap.
    code: Vec<u64>,
}

/// Where memory is given out from.
const FREE: u64 = 0x0900_0000;

impl MadeUp
{
    /// `game.exe` at 0x400000 with 0x1000 bytes, and a heap of 0x4000 at 0x1000000.
    pub fn game(width: Width) -> Self
    {
        let module = Module { name: "game.exe".to_string(), path: "C:/game/game.exe".to_string(), base: 0x40_0000, size: 0x1000 };
        let stretches = vec![(0x40_0000, vec![0; 0x1000]), (0x100_0000, vec![0; 0x4000])];
        return Self { width, modules: vec![module], stretches: Mutex::new(stretches), code: Vec::new() };
    }

    /// Say that a file which was loaded stands elsewhere than beside the game.
    pub fn set_path(&mut self, name: &str, path: &str)
    {
        for module in self.modules.iter_mut().filter(|module| return module.name == name)
        {
            module.path = path.to_string();
        }
    }

    /// Memory with a file in it, in place of what was there. Without a name it belongs to no file.
    pub fn load(&mut self, name: &str, base: u64, size: u64, is_code: bool)
    {
        if !name.is_empty()
        {
            self.modules.retain(|module| return module.name != name);
            let module = Module { name: name.to_string(), path: format!("C:/game/{name}"), base, size };
            // The program itself comes first.
            let place = if name == "game.exe" { 0 } else { self.modules.len() };
            self.modules.insert(place, module);
        }
        if is_code
        {
            self.code.push(base);
        }
        let bytes = vec![0; usize::try_from(size).expect("small")];
        let mut stretches = self.stretches.lock().expect("not poisoned");
        stretches.retain(|(at, _)| return *at != base);
        stretches.push((base, bytes));
        stretches.sort_by_key(|(at, _)| return *at);
    }

    pub fn put(&self, at: u64, bytes: &[u8])
    {
        self.write(at, bytes).expect("memory is there");
    }

    pub fn stretch_count(&self) -> usize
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
            return Region { at: *at, size, is_writable: true, is_executable: *at < 0x100_0000 || self.code.contains(at), is_mapped: false };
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
