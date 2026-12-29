//! A template that was read and can be run, as often as somebody wants.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::dialect::{Dialect, Includes};
use crate::fault::Fault;
use crate::outcome::{Outcome, RunOptions};
use crate::parsing;
use crate::running;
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

    /// Reads a script. `first` is the name and the text of a template that runs before it, and whose variables the
    /// script can use. Those that the script runs itself are looked for in `includes`.
    ///
    /// # Errors
    /// When one of them is not written the way its language is.
    pub fn parse_script(text: &str, first: Option<(&str, &str)>, includes: &dyn Includes) -> Result<Self, Fault>
    {
        return Ok(Self { program: parsing::parse_script(text, first, includes)? });
    }

    /// Runs it over `source`. It always comes to an end: what it may use is limited, and a
    /// fault, also one of a limit, leaves what was found before it.
    #[must_use]
    pub fn run(&self, source: &dyn ByteSource, options: &RunOptions) -> Outcome
    {
        return running::run(&self.program, source, options);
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
