//! How a place is written in a template or a layout: as a number, or counted from a mark of the file.

use crate::prelude::BTreeSet;
use sa_mod_manager_byte_editing::marks::Marks;
use sa_mod_manager_byte_editing::source::ByteSource;

/// Marks are looked for in a file up to this size. A save is smaller.
const MOST_LOOKED_AT: usize = 64 * 1024 * 1024;

/// The places of one file, as they are written out.
pub(super) struct CountedPlaces
{
    marks: Option<Marks>,
    /// The marks that a place was counted from.
    used: BTreeSet<usize>,
}

impl CountedPlaces
{
    pub(super) fn of(source: &dyn ByteSource) -> Self
    {
        let is_small = source.end() <= u64::try_from(MOST_LOOKED_AT).unwrap_or(u64::MAX);
        return Self { marks: if is_small { Marks::of(&source.bytes_up_to(0, MOST_LOOKED_AT)) } else { None }, used: BTreeSet::new() };
    }

    /// `0x40`, or `after_mark_3 + 0x40`.
    pub(super) fn in_template(&mut self, at: u64) -> String
    {
        let Some(from) = self.marks.as_ref().and_then(|marks| return marks.from_mark(at)) else
        {
            return format!("0x{at:X}");
        };
        self.used.insert(from.number);
        return format!("after_mark_{} + 0x{:X}", from.number, from.plus);
    }

    /// The same for a save layout.
    pub(super) fn in_layout(&mut self, at: u64) -> String
    {
        let Some(from) = self.marks.as_ref().and_then(|marks| return marks.from_mark(at)) else
        {
            return format!("0x{at:X}");
        };
        self.used.insert(from.number);
        return format!("{{ anchor = \"mark\", index = {}, plus = 0x{:X} }}", from.number, from.plus);
    }

    /// What has to stand before the places: where the marks are that they are counted from.
    pub(super) fn head(&self, format: &str) -> String
    {
        let Some(marks) = self.marks.as_ref().filter(|_| return !self.used.is_empty()) else
        {
            return String::new();
        };
        let (word, length) = (&marks.word, marks.word.len());
        let sign = if format == "layout" { "#" } else { "//" };
        let said = format!("{sign} The word {word} stands before each part of the file. Places are counted from it, as a part can have another\n{sign} length in the next file.\n");
        let bytes = word.bytes().map(|byte| return format!("0x{byte:02X}")).collect::<Vec<_>>().join(", ");
        let lines: String = match format
        {
            "layout" => format!("[[format.anchor]]\nid = \"mark\"\nmarker = \"{word}\"\nposition = \"after\"\n"),
            "hexpat" => self.used.iter().map(|number| return format!("u64 after_mark_{number} = std::mem::find_sequence({number}, {bytes}) + {length};\n")).collect(),
            _ =>
            {
                let search = format!("int64 AfterMark(int number)\n{{\n    local int64 at = -1;\n    local int i;\n    for (i = 0; i <= number; i++)\n        at = FindFirst(\"{word}\", 1, 0, 0, 0.0, 1, at + 1);\n    return at + {length};\n}}\n");
                let places: String = self.used.iter().map(|number| return format!("local int64 after_mark_{number} = AfterMark({number});\n")).collect();
                format!("{search}{places}")
            }
        };
        return format!("{said}{}{lines}\n", if format == "hexpat" { "import std.mem;\n" } else { "" });
    }
}
