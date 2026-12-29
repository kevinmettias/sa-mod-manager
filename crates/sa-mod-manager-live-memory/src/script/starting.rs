//! Scripts to begin with: one that takes an instruction out, and one that puts own code in its place. They find
//! their place by the bytes around it, so they still fit after the game was started anew, and mostly in another
//! version of it too.

use crate::space::{Module, Space};
use sa_mod_manager_byte_editing::search::{BytePattern, Query, SearchOptions, find_all};
use sa_mod_manager_machine_code::reading::{Flow, Instruction, LONGEST, instructions, pattern_of};
use std::fmt::Write;

/// What the script is to do with the instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish
{
    /// Nothing happens in its place.
    TakeOut,
    /// Own code is run in its place, and what stood there after it.
    OwnCode,
}

/// A jump to memory near by takes so many bytes.
const JUMP: usize = 5;
/// So many instructions are looked at for a row of bytes that is there once.
const MOST_ROW: usize = 24;
/// So far around it a jump into the middle of the replaced bytes is looked for.
const AROUND: u64 = 0x400;

/// An address in the text of an instruction as a place in its file, which holds after a restart too.
fn with_places(space: &dyn Space, text: &str) -> String
{
    let mut made = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("0x")
    {
        let (before, number) = rest.split_at(at);
        made.push_str(before);
        let digits = number.get(2..).unwrap_or_default();
        let length = digits.find(|letter: char| return !letter.is_ascii_hexdigit()).unwrap_or(digits.len());
        let (own, behind) = digits.split_at(length);
        let address = u64::from_str_radix(own, 16).ok();
        let module = address.and_then(|address| return space.modules().iter().find(|module| return module.holds(address)).map(|module| return (module, address)));
        match module
        {
            Some((module, address)) => {
                let _ = write!(made, "{}+{:X}", module.name, address.saturating_sub(module.base));
            }
            None => {
                let _ = write!(made, "{own}");
            }
        }
        rest = behind;
    }
    made.push_str(rest);
    return made;
}

fn module_of(space: &dyn Space, at: u64) -> Option<&Module>
{
    return space.modules().iter().find(|module| return module.holds(at));
}

/// The bytes from the place on, as far as they are needed to be there once in the file.
fn pattern_that_is_there_once(space: &dyn Space, module: &Module, at: u64, row: &[Instruction]) -> Option<String>
{
    return (1..=row.len()).find_map(|count| {
        let text = pattern_of(row.get(..count)?);
        let query = Query::Pattern(BytePattern::parse(&text).ok()?);
        let mut found = Vec::new();
        for region in space.regions().iter().filter(|region| return region.is_executable && module.holds(region.at))
        {
            let bytes = crate::space::SpaceBytes(space);
            found.extend(find_all(&bytes, region.at..region.end(), &query, SearchOptions { limit: 2, ..SearchOptions::default() }));
        }
        return (found.len() == 1 && found.first().is_some_and(|found| return found.at == at)).then_some(text);
    });
}

fn is_jumped_into(space: &dyn Space, at: u64, end: u64) -> bool
{
    let from = at.saturating_sub(AROUND);
    let bytes = |from: u64, to: u64| return space.bytes(from, usize::try_from(to.saturating_sub(from)).ok()?);
    let around = bytes(from, end.saturating_add(AROUND)).map(|bytes| return (from, bytes)).or_else(|| return bytes(at, end.saturating_add(AROUND)).map(|bytes| return (at, bytes)));
    let Some((from, bytes)) = around else
    {
        return false;
    };
    return instructions(&bytes, from, space.width(), usize::MAX).iter().any(|one| {
        return matches!(one.flow, Flow::Jump | Flow::Branch) && one.target.is_some_and(|target| return target > at && target < end);
    });
}

/// Write such a script for the instruction at `at`.
///
/// # Errors
/// When no instruction stands there, or it cannot be replaced.
pub fn starting_script(space: &dyn Space, at: u64, wish: Wish) -> Result<String, String>
{
    // The place of a value has bytes too, and most bytes can be read as some instruction.
    if !space.regions().iter().any(|region| return region.is_executable && at >= region.at && at < region.end())
    {
        return Err(format!("no code stands at {}; watch what writes there, and take the place of that instruction", space.name_of(at)));
    }
    let most = MOST_ROW.saturating_mul(LONGEST);
    let bytes = (1..=MOST_ROW).rev().find_map(|count| return space.bytes(at, count.saturating_mul(LONGEST).min(most))).or_else(|| return (1..=LONGEST).rev().find_map(|count| return space.bytes(at, count)));
    let row = instructions(&bytes.unwrap_or_default(), at, space.width(), MOST_ROW);
    let row: Vec<Instruction> = row.into_iter().take_while(|one| return !one.text.starts_with("db ")).collect();
    if row.is_empty()
    {
        return Err(format!("no instruction begins at {}", space.name_of(at)));
    }
    let needed = if wish == Wish::OwnCode { JUMP } else { 1 };
    let mut length = 0_usize;
    let replaced: Vec<&Instruction> = row.iter().take_while(|one| {
        let is_needed = length < needed;
        length = if is_needed { length.saturating_add(one.bytes.len()) } else { length };
        return is_needed;
    }).collect();
    if length < needed
    {
        return Err("too few instructions stand there for a jump to other code".to_string());
    }
    let end = at.saturating_add(u64::try_from(length).unwrap_or(0));
    if wish == Wish::OwnCode && is_jumped_into(space, at, end)
    {
        return Err("another part of the code jumps into the middle of these instructions; choose the one before or behind it".to_string());
    }
    let name = format!("place_{:X}", module_of(space, at).map_or(at, |module| return at.saturating_sub(module.base)));
    let found = module_of(space, at).and_then(|module| return Some((module, pattern_that_is_there_once(space, module, at, &row)?)));
    let (search, place) = match &found
    {
        Some((module, pattern)) => (format!("aobscanmodule({name},{},{pattern})\nregistersymbol({name})\n", module.name), name.clone()),
        // Without bytes of its own it is found by where it is, in this version of the game alone.
        None => (String::new(), space.name_of(at).replace("0x", "")),
    };
    let forget = if found.is_some() { format!("unregistersymbol({name})\n") } else { String::new() };
    let old: Vec<String> = replaced.iter().flat_map(|one| return &one.bytes).map(|byte| return format!("{byte:02X}")).collect();
    let old = old.join(" ");
    let lines: Vec<String> = replaced.iter().map(|one| return format!("  {}", with_places(space, &one.text))).collect();
    let lines = lines.join("\n");
    let near = if found.is_some() { name.clone() } else { place.clone() };
    return Ok(match wish
    {
        Wish::TakeOut => format!("[ENABLE]\n{search}\n{place}:\n  // {}\n  nop {length:X}\n\n[DISABLE]\n{place}:\n  db {old}\n{forget}", lines.trim()),
        Wish::OwnCode => {
            let rest = length.saturating_sub(JUMP);
            let fill = if rest > 0 { format!("  nop {rest:X}\n") } else { String::new() };
            format!(
                "[ENABLE]\n{search}alloc(own_code,$1000,{near})\nlabel(go_back)\n\nown_code:\n  // Your own code goes here. What stood in its place follows.\n{lines}\n  jmp go_back\n\n{place}:\n  jmp own_code\n{fill}go_back:\n\n[DISABLE]\n{place}:\n  db {old}\n{forget}dealloc(own_code)\n"
            )
        }
    });
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::made_up::MadeUp;
    use crate::place::Names;
    use crate::script::{switch_off, switch_on};
    use sa_mod_manager_machine_code::Width;

    const CODE: u64 = 0x40_0300;
    /// `sub [eax+10],ecx`, `mov edx,[eax+10]`, `call 0x400100`, `ret`
    const DAMAGE: [u8; 12] = [0x29, 0x48, 0x10, 0x8B, 0x50, 0x10, 0xE8, 0xF5, 0xFD, 0xFF, 0xFF, 0xC3];

    fn game() -> MadeUp
    {
        let game = MadeUp::game(Width::Bits32);
        game.put(0x40_0000, &[0xCC; 0x1000]);
        game.put(CODE, &DAMAGE);
        // The first instruction alone is there twice.
        game.put(0x40_0800, &DAMAGE[..3]);
        return game;
    }

    fn shown(game: &MadeUp, at: u64, count: usize) -> Vec<String>
    {
        return instructions(&game.bytes(at, 64).expect("there"), at, Width::Bits32, count).into_iter().map(|one| return one.text).collect();
    }

    #[test]
    fn an_instruction_is_taken_out_and_comes_back()
    {
        let game = game();
        let script = starting_script(&game, CODE, Wish::TakeOut).expect("a script");
        assert!(script.contains("aobscanmodule(place_300,game.exe,29 48 10 8B 50 10)"), "{script}");
        let applied = switch_on(&game, &script, &Names::new()).unwrap_or_else(|why| panic!("{why}\n{script}"));
        assert_eq!(game.bytes(CODE, 6).expect("there"), [0x90, 0x90, 0x90, 0x8B, 0x50, 0x10]);
        switch_off(&game, &script, &Names::new(), &applied).expect("switched off");
        assert_eq!(game.bytes(CODE, 12).expect("there"), DAMAGE);
    }

    #[test]
    fn own_code_stands_before_what_was_there()
    {
        let game = game();
        for (at, own, behind) in [(CODE, vec!["sub [eax+0x10],ecx", "mov edx,[eax+0x10]"], CODE + 6), (CODE + 6, vec!["call 0x400100"], CODE + 11)]
        {
            let script = starting_script(&game, at, Wish::OwnCode).expect("a script");
            let applied = switch_on(&game, &script, &Names::new()).unwrap_or_else(|why| panic!("{why}\n{script}"));
            let code = applied.reserved["own_code"];
            assert_eq!(shown(&game, at, 1), [format!("jmp 0x{code:X}")]);
            let wanted: Vec<String> = own.iter().map(ToString::to_string).chain([format!("jmp 0x{behind:X}")]).collect();
            assert_eq!(shown(&game, code, wanted.len()), wanted, "{script}");
            switch_off(&game, &script, &Names::new(), &applied).expect("switched off");
            assert_eq!(game.bytes(CODE, 12).expect("there"), DAMAGE);
        }
    }

    #[test]
    fn a_64_bit_script_reaches_what_stands_beside_the_code()
    {
        let game = MadeUp::game(Width::Bits64);
        game.put(0x40_0000, &[0xCC; 0x1000]);
        // `mov eax,[rip+0x100]`, `ret`
        game.put(CODE, &[0x8B, 0x05, 0, 1, 0, 0, 0xC3]);
        let script = starting_script(&game, CODE, Wish::OwnCode).expect("a script");
        assert!(script.contains("[game.exe+406]"), "{script}");
        let applied = switch_on(&game, &script, &Names::new()).unwrap_or_else(|why| panic!("{why}\n{script}"));
        let code = applied.reserved["own_code"];
        let moved = instructions(&game.bytes(code, 16).expect("there"), code, Width::Bits64, 1);
        assert_eq!((moved[0].memory, moved[0].text.as_str()), (Some(0x40_0406), "mov eax,[0x400406]"));
    }

    #[test]
    fn a_place_that_cannot_be_replaced_is_refused_in_words()
    {
        let game = game();
        game.put(0x100_0000, &DAMAGE);
        assert!(starting_script(&game, 0x100_0000, Wish::TakeOut).expect_err("it is a value").contains("no code stands"));
        assert!(starting_script(&game, 0x10, Wish::TakeOut).expect_err("nothing is there").contains("no code stands"));
        game.put(0x40_0F00, &[0xFF; 16]);
        assert!(starting_script(&game, 0x40_0F00, Wish::TakeOut).expect_err("it is no instruction").contains("no instruction"));
        // `jmp` to the second instruction from right behind the code.
        game.put(CODE + 12, &[0xEB, 0xF5]);
        assert!(starting_script(&game, CODE, Wish::OwnCode).expect_err("it is jumped into").contains("into the middle"));
        assert!(starting_script(&game, CODE, Wish::TakeOut).is_ok());
    }
}
