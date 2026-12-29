//! Where code leads that leaves its own file: into another one, or into memory without a file, which mostly is
//! a stopover on the way to a mod.

use crate::space::{Module, Region, Space};
use sa_mod_manager_machine_code::reading::{Flow, Instruction, instructions};

/// So many instructions of a stopover are read to see where it leads.
const STOPOVER: usize = 48;
/// Jumps lead from one to the next, but not without end.
const MOST_STOPOVERS: usize = 4;
/// A number that this divides is taken for a size, and not for a place.
const ROUND: u64 = 0x1000;

/// Where the ways lead that go out of one file.
pub struct Ways<'space>
{
    space: &'space dyn Space,
    home: Option<&'space Module>,
    /// Where code can run, in ascending order.
    runs: Vec<Region>,
}

/// Something outside of the own file that an instruction speaks of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Elsewhere
{
    /// A place in another file.
    Place(u64),
    /// Code in memory without a file, from which the file of this name is reached in the end.
    Through(String),
}

impl<'space> Ways<'space>
{
    /// The ways out of `home`. Without one, every file is another.
    #[must_use]
    pub fn out_of(space: &'space dyn Space, home: Option<&'space Module>) -> Self
    {
        let mut runs = space.regions();
        runs.retain(|region| return region.is_executable);
        return Self { space, home, runs };
    }

    /// What an instruction speaks of outside of the own file: where it goes, or the place that it reads,
    /// writes or hands on.
    #[must_use]
    pub fn elsewhere(&self, one: &Instruction) -> Option<Elsewhere>
    {
        let modules = self.space.modules();
        if let Some(leads_to) = self.leap(one)
        {
            if modules.iter().any(|module| return module.holds(leads_to))
            {
                return Some(Elsewhere::Place(leads_to));
            }
            let reached = self.reached(leads_to).and_then(|index| return modules.get(index));
            return reached.map(|module| return Elsewhere::Through(module.name.clone()));
        }
        let is_there = |place: &u64| return !is_size(*place) && self.home.is_none_or(|home| return !home.holds(*place)) && modules.iter().any(|module| return module.holds(*place));
        return one.number.filter(is_there).or(one.memory.filter(is_there)).map(Elsewhere::Place);
    }

    /// Whether code can run there that is not the program's own.
    #[must_use]
    pub fn is_foreign_code(&self, at: u64) -> bool
    {
        if self.home.is_some_and(|home| return home.holds(at))
        {
            return false;
        }
        let after = self.runs.partition_point(|region| return region.at <= at);
        return after.checked_sub(1).and_then(|index| return self.runs.get(index)).is_some_and(|region| return at < region.end());
    }

    /// Where a jump or a call leads to, when it leaves the program.
    #[must_use]
    pub fn leap(&self, one: &Instruction) -> Option<u64>
    {
        if !matches!(one.flow, Flow::Jump | Flow::Call | Flow::Branch)
        {
            return None;
        }
        let through = || return self.space.pointer(one.memory?);
        return one.target.or_else(through).filter(|leads_to| return self.is_foreign_code(*leads_to));
    }

    /// The file that is reached from `at` in the end. Between the game and a mod there is often a little
    /// code in memory of its own, which saves what the game needs and goes on. A library of the system that
    /// it calls on its way has nothing to do with who made it.
    #[must_use]
    pub fn reached(&self, at: u64) -> Option<usize>
    {
        let mut ahead = vec![at];
        let mut seen = Vec::new();
        while let Some(at) = ahead.pop()
        {
            if let Some((index, module)) = self.space.modules().iter().enumerate().find(|(_, module)| return module.holds(at))
            {
                if seen.is_empty() || !is_of_system(module)
                {
                    return Some(index);
                }
                continue;
            }
            if seen.len() >= MOST_STOPOVERS || seen.contains(&at)
            {
                continue;
            }
            seen.push(at);
            let room = (1..=STOPOVER).rev().find_map(|count| return self.space.bytes(at, count.saturating_mul(4)));
            let code = instructions(&room.unwrap_or_default(), at, self.space.width(), STOPOVER);
            let mut next = Vec::new();
            // An address that is only handed on may be that of a function, and one that is read may be that of
            // the way back into the game. So they are followed when no jump and no call leads on.
            let mut handed_on = Vec::new();
            let mut read = Vec::new();
            for one in &code
            {
                if let Some(leads_to) = self.leap(one)
                {
                    next.push(leads_to);
                }
                else
                {
                    let is_foreign = |leads_to: &u64| return self.is_foreign_code(*leads_to);
                    handed_on.extend(one.number.filter(is_foreign));
                    read.extend(one.memory.and_then(|memory| return self.space.pointer(memory)).filter(is_foreign));
                }
                if one.flow == Flow::Jump || one.flow == Flow::Return
                {
                    break;
                }
            }
            // The first way out is the one to follow first.
            next.extend(handed_on);
            next.extend(read);
            ahead.extend(next.into_iter().rev());
        }
        return None;
    }
}

/// Whether a number is more likely the size of something than a place.
pub(crate) fn is_size(number: u64) -> bool
{
    return number.checked_rem(ROUND) == Some(0);
}

/// Whether a file came with Windows or with a driver.
pub(crate) fn is_of_system(module: &Module) -> bool
{
    return module.path.replace('/', "\\").to_lowercase().contains(":\\windows\\");
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::made_up::MadeUp;
    use sa_mod_manager_machine_code::Width;

    #[test]
    fn an_instruction_tells_what_it_speaks_of_in_another_file()
    {
        let mut space = MadeUp::game(Width::Bits32);
        space.load("game.exe", 0x40_0000, 0x3000, true);
        space.load("hook.asi", 0x200_0000, 0x3000, true);
        space.load("", 0x300_0000, 0x1000, true);
        // jmp 2000040h
        space.put(0x300_0000, &[0xE9, 0x3B, 0, 0, 0xFF]);
        let ways = Ways::out_of(&space, space.modules().first());
        let told = |bytes: &[u8]| {
            let one = instructions(bytes, 0x40_1000, Width::Bits32, 1).pop().expect("an instruction");
            return ways.elsewhere(&one);
        };
        assert_eq!(told(&[0xE8, 0x1B, 0xF0, 0xBF, 0x01]), Some(Elsewhere::Place(0x200_0020)), "call 2000020h");
        assert_eq!(told(&[0xE9, 0xFB, 0xEF, 0xBF, 0x02]), Some(Elsewhere::Through("hook.asi".to_string())), "jmp 3000000h");
        assert_eq!(told(&[0x68, 0x04, 0x20, 0, 0x02]), Some(Elsewhere::Place(0x200_2004)), "push 2002004h");
        assert_eq!(told(&[0xA1, 0x08, 0x20, 0, 0x02]), Some(Elsewhere::Place(0x200_2008)), "mov eax,[2002008h]");
        assert_eq!(told(&[0x68, 0, 0x20, 0, 0x02]), None, "push 2002000h, which is a size");
        assert_eq!(told(&[0x68, 0x04, 0x20, 0x40, 0]), None, "push 402004h, which is its own");
        assert_eq!(told(&[0x90]), None);
    }
}
