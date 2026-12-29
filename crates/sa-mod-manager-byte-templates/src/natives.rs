//! What a template can use without anybody having written it: the functions and types of
//! the usual library of `ImHex`, and the functions of the 010 Editor.

#![expect(clippy::unnecessary_wraps, reason = "every built-in function has the one signature that the tables ask for")]

mod changing;
mod checksums;
mod conversions;
mod core;
mod digests;
mod file_names;
mod files;
mod formats;
mod given;
mod hex_operation;
mod json;
mod layout;
mod library_types;
mod maths;
mod memory;
mod moments;
mod open_files;
mod printing;
mod questions;
mod scanning;
mod searching;
mod sections;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
mod selection;
mod text_lines;
mod texts;
mod window;

pub(crate) use self::library_types::{LibraryType, place_library_type};

use crate::dialect::Dialect;
use crate::machine::{Machine, Stop, Value};
use crate::names::Name;
use crate::syntax::{Callee, Program};
use std::collections::HashMap;

/// A function that is built in, with what it is given.
pub(crate) type Run = for<'m, 't, 'v> fn(&'m mut Machine<'t>, &'v [Value]) -> Result<Value, Stop>;

/// Functions by their names.
type Table = &'static [(&'static str, Run)];

const PATTERNS: [Table; 9] = [core::PATTERNS, checksums::PATTERNS, sections::PATTERNS, window::PATTERNS, formats::PATTERNS, memory::PATTERNS, texts::PATTERNS, maths::PATTERNS, moments::PATTERNS];
const TEMPLATES: [Table; 15] = [
    changing::TEMPLATES,
    open_files::TEMPLATES,
    selection::TEMPLATES,
    files::TEMPLATES,
    printing::TEMPLATES,
    texts::TEMPLATES,
    maths::TEMPLATES,
    moments::TEMPLATES,
    window::TEMPLATES,
    digests::TEMPLATES,
    conversions::TEMPLATES,
    file_names::TEMPLATES,
    questions::TEMPLATES,
    searching::TEMPLATES,
    text_lines::TEMPLATES,
];
/// The ones that write into something that they are given.
const WRITERS: [Table; 12] = [
    changing::WRITERS,
    hex_operation::WRITERS,
    selection::WRITERS,
    files::WRITERS,
    printing::WRITERS,
    texts::WRITERS,
    digests::WRITERS,
    conversions::WRITERS,
    moments::WRITERS,
    scanning::WRITERS,
    searching::WRITERS,
    text_lines::WRITERS,
];

/// The function of that name, when it is built in.
pub(crate) fn find(dialect: Dialect, name: &str) -> Option<Callee>
{
    let among = |tables: &[Table]| return tables.iter().flat_map(|table| return table.iter()).find(|(own, _)| return *own == name).map(|(_, run)| return *run);
    return match dialect
    {
        Dialect::Pattern => among(&PATTERNS).map(Callee::Native),
        Dialect::Template | Dialect::Script if window::is_for_colored_text(name) => Some(Callee::Native(given::nothing)),
        Dialect::Template | Dialect::Script => among(&TEMPLATES).map(Callee::Native).or_else(|| return among(&WRITERS).map(Callee::Writer)),
    };
}

/// The constants that the 010 Editor has, as far as a program speaks of them.
pub(crate) fn constants(program: &Program) -> HashMap<Name, Value>
{
    if program.dialect == Dialect::Pattern
    {
        return HashMap::new();
    }
    return program.names.all().filter_map(|(name, text)| return window::constant(text).or_else(|| return hex_operation::constant(text)).or_else(|| return digests::constant(text)).or_else(|| return questions::constant(text)).map(|number| return (name, Value::Whole(number)))).collect();
}
