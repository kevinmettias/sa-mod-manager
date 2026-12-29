//! What the code of the running game speaks of, beyond the borders of the file that it is in.

use super::GameMemory;
use crate::prelude::fs;
use crate::workspace::code_names::{CodeNames, text_there};
use sa_mod_manager_live_memory::space::Space;
use sa_mod_manager_live_memory::ways::{Elsewhere, Ways};
use sa_mod_manager_machine_code::reading::Instruction;

/// The names for the code around one place.
pub struct NamedCode<'game>
{
    memory: &'game GameMemory,
    /// Those of the file it is in. Code that a mod made while the game ran is in none.
    names: Option<CodeNames>,
    ways: Ways<'game>,
}

impl GameMemory
{
    /// The names for the code at a place. Its file is read anew, so ask once for many instructions.
    pub fn named_code(&self, at: u64) -> NamedCode<'_>
    {
        let home = self.program.modules().iter().find(|module| return module.holds(at));
        let names = home.and_then(|module| return CodeNames::of(&fs::read(&module.path).ok()?, Some(module.base)));
        return NamedCode { memory: self, names, ways: Ways::out_of(&self.program, home) };
    }
}

impl NamedCode<'_>
{
    /// What an instruction speaks of, in words: a function, a text, a value, or a place in another file.
    #[must_use]
    pub fn meaning(&self, one: &Instruction) -> Option<String>
    {
        let read = |at: u64, length: usize| return self.memory.bytes_there(at, length);
        if let Some(meaning) = self.names.as_ref().and_then(|names| return names.meaning(one, &read))
        {
            return Some(meaning);
        }
        return Some(match self.ways.elsewhere(one)?
        {
            Elsewhere::Place(at) =>
            {
                let text = one.number.filter(|number| return *number == at).and_then(|at| return text_there(at, &read));
                text.unwrap_or_else(|| return self.memory.program.name_of(at))
            }
            Elsewhere::Through(name) => format!("goes on to {name}"),
        });
    }
}
