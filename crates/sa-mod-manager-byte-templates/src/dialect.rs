//! The two languages, and where the other files come from that a template asks for.

/// The language a template is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dialect
{
    /// The pattern language of `ImHex`: `.hexpat` and `.pat`.
    Pattern,
    /// A binary template of the 010 Editor: `.bt`.
    Template,
}

impl Dialect
{
    /// The language that files of this name are written in.
    #[must_use]
    pub fn of_file_name(name: &str) -> Option<Self>
    {
        let (_, ending) = name.rsplit_once('.')?;
        return match ending.to_ascii_lowercase().as_str()
        {
            "hexpat" | "pat" => Some(Self::Pattern),
            "bt" => Some(Self::Template),
            _ => None,
        };
    }
}

/// The files that a template may ask for. Whoever calls decides where they are looked for.
pub trait Includes
{
    /// The text of `path`, which is written as in `#include <std/mem.pat>`.
    /// `import std.mem;` asks for the same file.
    fn text_of(&self, path: &str) -> Option<String>;
}

/// Knows no other file. What the common libraries offer is built in and works without them.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoIncludes;

impl Includes for NoIncludes
{
    fn text_of(&self, _path: &str) -> Option<String>
    {
        return None;
    }
}
