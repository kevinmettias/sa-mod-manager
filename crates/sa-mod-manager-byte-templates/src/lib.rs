//! Descriptions of binary formats, and the tree of fields they find in a file.
//!
//! People describe formats in two languages: the patterns of `ImHex` and the templates of
//! the 010 Editor. They read differently and mean much the same, so each has a parser of
//! its own, and one syntax tree and one machine that runs it serve both.

mod dialect;
mod fault;
mod field;
mod machine;
mod names;
mod natives;
mod outcome;
mod parsing;
mod preparation;
mod running;
mod syntax;
mod template;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod trials;
mod words;

pub use self::dialect::{Dialect, Includes, NoIncludes};
pub use self::fault::Fault;
pub use self::field::{Field, FieldValue};
pub use self::outcome::{Level, MadeFile, Message, NamedDifference, NamedValue, Outcome, Question, RunOptions, ValueDifferences, Walked, compared};
pub use self::template::Template;
