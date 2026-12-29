//! A template that was read and can be run, as often as somebody wants.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::dialect::{Dialect, Includes};
use crate::fault::Fault;
use crate::machine::Machine;
use crate::outcome::{Outcome, RunOptions};
use crate::parsing;
use crate::syntax::Program;
use sa_mod_manager_byte_editing::search::BytePattern;
use sa_mod_manager_byte_editing::source::ByteSource;

#[derive(Debug)]
pub struct Template
{
    program: Program,
}

impl Template
{
    /// Reads a template, and the files it asks for.
    ///
    /// # Errors
    /// When it is not written the way its language is, or asks for a file that nobody has.
    pub fn parse(text: &str, dialect: Dialect, includes: &dyn Includes) -> Result<Self, Fault>
    {
        return Ok(Self { program: parsing::parse(text, dialect, includes)? });
    }

    /// Runs it over `source`. It always comes to an end: what it may use is limited, and a
    /// fault, also one of a limit, leaves what was found before it.
    #[must_use]
    pub fn run(&self, source: &dyn ByteSource, options: &RunOptions) -> Outcome
    {
        return Machine::new(&self.program, source, options).run();
    }

    /// What it says it is for.
    #[must_use]
    pub fn description(&self) -> Option<&str>
    {
        return self.program.pragmas.description.as_deref();
    }

    /// The bytes that files of its format have, and where. A negative place counts from the end.
    #[must_use]
    pub fn magic(&self) -> Vec<(BytePattern, i64)>
    {
        return self.program.pragmas.magic.clone();
    }

    #[must_use]
    pub fn dialect(&self) -> Dialect
    {
        return self.program.dialect;
    }
}
