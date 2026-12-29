//! `memory pause`, `resume` and `script`: letting the game stand still, and a script to begin with for one of
//! its instructions.

use crate::live_memory::script::starting::Wish;
use crate::live_memory::system::pause;
use crate::live_memory::table::Entry;
use crate::prelude::{AppError, Path, write_text_atomic};
use crate::workspace::game_memory::Purpose;
use crate::workspace::game_memory::kept::{keep_own_table, own_table};
use super::{Given, open, told};

pub(super) fn stand(given: Given, is_still: bool) -> Result<(), AppError>
{
    given.nothing_more()?;
    let memory = open(&given, Purpose::Change)?;
    if is_still
    {
        pause::pause(&memory.program).map_err(told)?;
        println!("the game stands still; `memory resume` lets it go on");
        return Ok(());
    }
    println!("{}", if pause::resume(&memory.program) { "the game goes on" } else { "the game does not stand still" });
    return Ok(());
}

/// Print such a script, write it to a file, or with `--name` add it to the table.
pub(super) fn script(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Look)?;
    let at = memory.place(&place)?;
    let script = memory.starting_script(at, if given.has("--own") { Wish::OwnCode } else { Wish::TakeOut })?;
    if let Some(name) = given.value("--name")
    {
        let mut own = own_table(memory.game_root())?;
        let entry = Entry { name: name.to_string(), group: given.value("--group").unwrap_or_default().to_string(), script: Some(script), ..Entry::default() };
        let id = own.put(entry)?;
        keep_own_table(memory.game_root(), &own)?;
        println!("added as `{id}`; `memory on {id}` switches it on");
        return Ok(());
    }
    let Some(out) = given.value("--out") else
    {
        print!("{script}");
        return Ok(());
    };
    write_text_atomic(Path::new(out), &script)?;
    println!("written to {out}");
    return Ok(());
}
