//! Colours, and what a template asks of the window it usually runs in.

use super::Table;
use super::given::nothing;
use crate::machine::{Machine, Stop, Value, color_of_number};

pub(super) const PATTERNS: Table = &[
    ("std::unimplemented", unimplemented),
    ("hex::core::add_virtual_file", nothing),
    ("hex::prv::get_information", |_, _| return Ok(Value::text(""))),
    ("hex::dec::demangle", same),
];

pub(super) const TEMPLATES: Table = &[
    ("SetBackColor", set_back_color),
    ("SetColor", set_color),
    ("SetForeColor", nothing),
    ("SetStyle", nothing),
    ("GetBackColor", back_color),
    ("GetForeColor", |_, _| return Ok(Value::Whole(NO_COLOR))),
    ("GetReadOnly", nothing),
    ("SetReadOnly", nothing),
    ("RequiresVersion", nothing),
    ("RequiresFile", nothing),
    ("DisplayFormatHex", nothing),
    ("DisplayFormatDecimal", nothing),
    ("DisplayFormatBinary", nothing),
    ("DisplayFormatOctal", nothing),
    ("OutputPaneClear", nothing),
    ("OutputPaneSave", nothing),
    ("ClearOutput", nothing),
    ("ExpandAll", nothing),
    ("AddBookmark", nothing),
    ("RemoveBookmark", nothing),
    ("GetNumBookmarks", nothing),
    ("GetBookmarkPos", nothing),
    ("GetBookmarkArraySize", nothing),
    ("GetBookmarkName", |_, _| return Ok(Value::text(""))),
    ("GetBookmarkType", |_, _| return Ok(Value::text(""))),
    ("SetProgress", nothing),
    ("ThemeAutoScaleColors", nothing),
    ("DisasmSetMode", nothing),
    ("InsertFile", nothing),
    ("Sleep", nothing),
    ("DisableUndo", nothing),
    ("EnableUndo", nothing),
    ("IsUndoEnabled", nothing),
    ("IsNoUIMode", nothing),
    ("SetFileInterface", nothing),
    ("GetFileInterface", |_, _| return Ok(Value::text("Hex"))),
    ("GetSectorSize", |_, _| return Ok(Value::Whole(512))),
    ("GetBytesPerLine", |_, _| return Ok(Value::Whole(16))),
    ("ProcessLocalToHeapAddress", same),
    ("Random", random),
    ("SRand", seed),
];
/// What stands for no colour at all.
const NO_COLOR: i128 = 0xFFFF_FFFF;

/// Everything that only colours the text of a program, of which nothing is shown here.
pub(super) fn is_for_colored_text(name: &str) -> bool
{
    return name.starts_with("Highlight");
}

/// Colours have blue in their highest byte, and the one with a fourth byte is none.
pub(super) fn constant(name: &str) -> Option<i128>
{
    // dispatch-table: allow: the names of a fixed vocabulary
    return Some(match name
    {
        "cBlack" | "FINDMETHOD_NORMAL" | "sNone" | "sHeader" | "sSize" | "sData" | "sGap" | "sMarker" => 0,
        "cRed" => 0x00_00FF,
        "cDkRed" => 0x00_0080,
        "cLtRed" => 0x80_80FF,
        "cGreen" => 0x00_FF00,
        "cDkGreen" => 0x00_8000,
        "cLtGreen" => 0x80_FF80,
        "cBlue" => 0xFF_0000,
        "cDkBlue" => 0x80_0000,
        "cLtBlue" => 0xFF_8080,
        "cPurple" => 0xFF_00FF,
        "cDkPurple" => 0x80_0080,
        "cLtPurple" => 0xFF_E0FF,
        "cAqua" => 0xFF_FF00,
        "cDkAqua" => 0x80_8000,
        "cLtAqua" => 0xFF_FFE0,
        "cYellow" => 0x00_FFFF,
        "cDkYellow" => 0x00_8080,
        "cLtYellow" => 0x80_FFFF,
        "cDkGray" => 0x40_4040,
        "cGray" => 0x80_8080,
        "cSilver" => 0xC0_C0C0,
        "cLtGray" => 0xE0_E0E0,
        "cWhite" => 0xFF_FFFF,
        "cNone" => NO_COLOR,
        "FINDMETHOD_WILDCARDS" => 1,
        "FINDMETHOD_REGEX" => 2,
        // Texts are kept as they are and code as its bytes, so which one it is changes nothing.
        _ if ["CHARSET_", "DISASM_", "HIGHLIGHT_"].iter().any(|kind| return name.starts_with(kind)) => 0,
        _ => return None,
    });
}

/// `Random(most)`: a number from 0 up to one below `most`. The first begins somewhere else each time.
fn random(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let most = u64::try_from(machine.given_whole(given, 0)?).unwrap_or_default();
    let clock = || return std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |since| return u64::from(since.subsec_nanos()) ^ since.as_secs());
    // Each number is the last one plus a fixed step, stirred well.
    let state = machine.script.random.unwrap_or_else(clock).wrapping_add(0x9E37_79B9_7F4A_7C15);
    machine.script.random = Some(state);
    let stirred = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let stirred = (stirred ^ (stirred >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    return Ok(Value::of_length((stirred ^ (stirred >> 31)).checked_rem(most).unwrap_or(0)));
}

fn seed(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let seed = machine.given_whole(given, 0)?;
    machine.script.random = Some(u64::try_from(seed & i128::from(u64::MAX)).unwrap_or_default());
    return Ok(Value::Nothing);
}

fn set_back_color(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let color = machine.given_whole(given, 0)?;
    machine.color = color_of_number(color);
    return Ok(Value::Whole(0));
}

fn back_color(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.color.map_or(NO_COLOR, |[red, green, blue]| return i128::from(u32::from_le_bytes([red, green, blue, 0])));
    return Ok(Value::Whole(number));
}

/// The colour of the letters comes first, and only the one behind them is shown here.
fn set_color(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let color = machine.given_whole(given, 1)?;
    machine.color = color_of_number(color);
    return Ok(Value::Whole(0));
}

fn unimplemented(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Err(machine.fault("whoever wrote this template has not done this part of it"));
}

/// The names of functions are left the way their compiler wrote them.
fn same(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return machine.given(given, 0);
}
