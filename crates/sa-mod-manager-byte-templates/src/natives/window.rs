//! Colours, and what a template asks of the window it usually runs in.

use super::Table;
use super::given::nothing;
use crate::machine::{Machine, Stop, Value, color_of_number};

pub(super) const PATTERNS: Table = &[
    ("std::unimplemented", unimplemented),
    ("hex::core::add_virtual_file", nothing),
    ("hex::prv::get_information", no_text),
    ("hex::dec::demangle", same),
    ("hex::dec::zlib_decompress", unpack),
    ("hex::dec::bzip_decompress", unpack),
    ("hex::dec::lzma_decompress", unpack),
    ("hex::dec::zstd_decompress", unpack),
    ("hex::dec::lz4_decompress", unpack),
    ("hex::dec::lzf_decompress", unpack),
];

pub(super) const TEMPLATES: Table = &[
    ("SetBackColor", set_back_color),
    ("SetColor", set_color),
    ("SetForeColor", nothing),
    ("SetStyle", nothing),
    ("GetFileName", no_text),
    ("GetFileNameW", no_text),
    ("GetFilePath", no_text),
    ("GetTemplateName", no_text),
    ("GetEnv", no_text),
    ("GetNumArgs", nothing),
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
    ("SetCursorPos", nothing),
    ("GetCursorPos", nothing),
    ("SetSelection", nothing),
    ("SetProgress", nothing),
    ("ThemeAutoScaleColors", nothing),
    ("DisasmSetMode", nothing),
    ("FileSelect", nothing),
    ("GetFileNum", nothing),
    ("InsertFile", nothing),
    ("MessageBox", nothing),
    ("Sleep", nothing),
];

/// Colours have blue in their highest byte, and the one with a fourth byte is none.
pub(super) fn constant(name: &str) -> Option<i128>
{
    // dispatch-table: allow: the names of a fixed vocabulary
    return Some(match name
    {
        "cBlack" | "FINDMETHOD_NORMAL" => 0,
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
        "cNone" => 0xFFFF_FFFF,
        "FINDMETHOD_WILDCARDS" => 1,
        "FINDMETHOD_REGEX" => 2,
        _ => return None,
    });
}

fn set_back_color(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let color = machine.given_whole(given, 0)?;
    machine.color = color_of_number(color);
    return Ok(Value::Whole(0));
}

/// The colour of the letters comes first, and only the one behind them is shown here.
fn set_color(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let color = machine.given_whole(given, 1)?;
    machine.color = color_of_number(color);
    return Ok(Value::Whole(0));
}

fn no_text(_machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::text(""));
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

/// Says that nothing came of it, which templates are prepared for.
fn unpack(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    machine.warn_once("the template unpacks something, which is left packed here");
    return Ok(Value::Flag(false));
}
