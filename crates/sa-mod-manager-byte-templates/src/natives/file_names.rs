//! Taking the name of a file apart, and what templates ask about other files. There are none
//! for them: a template only sees the one that it is run over.

use super::Table;
use super::given::nothing;
use crate::machine::{Machine, Stop, Value};

pub(super) const TEMPLATES: Table = &[
    ("FileNameGetBase", base),
    ("FileNameGetBaseW", base),
    ("FileNameGetPath", path),
    ("FileNameGetPathW", path),
    ("FileNameGetExtension", extension),
    ("FileNameGetExtensionW", extension),
    ("FileNameSetExtension", with_extension),
    ("FileNameSetExtensionW", with_extension),
    ("GetFileName", no_text),
    ("GetFileNameW", no_text),
    ("GetFilePath", no_text),
    ("GetTemplateName", no_text),
    ("GetTemplateFileName", no_text),
    ("GetTempDirectory", no_text),
    ("GetTempFileName", no_text),
    ("GetCurrentDirectory", no_text),
    ("GetWorkingDirectory", no_text),
    ("GetEnv", no_text),
    ("GetArg", no_text),
    ("GetNumArgs", nothing),
    ("GetFileNum", nothing),
    ("FileCount", |_, _| return Ok(Value::Whole(1))),
    ("FileExists", nothing),
    ("DirectoryExists", nothing),
    ("FileClose", nothing),
    ("FileSelect", nothing),
    ("FileOpen", refused),
    ("FileNew", refused),
    ("FindOpenFile", refused),
    ("FindOpenFileW", refused),
    ("FileSaveRange", refused),
    ("MakeDir", refused),
    ("CopyFile", refused),
    ("DeleteFile", refused),
    ("RenameFile", refused),
    ("Exec", refused),
    ("RunTemplate", refused),
    ("FindFiles", |machine, _| return machine.made_group(vec![("filecount", Value::Whole(0)), ("dircount", Value::Whole(0))])),
];

fn no_text(_machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::text(""));
}

/// What a template is told when it wants to do something with another file.
fn refused(machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    machine.warn_once("the template wants to do something with other files, which it cannot here");
    return Ok(Value::Whole(-1));
}

/// Where the name begins behind its folders.
fn begin_of_name(text: &[u8]) -> usize
{
    return text.iter().rposition(|byte| return matches!(byte, b'/' | b'\\')).map_or(0, |last| return last.saturating_add(1));
}

/// Where the last point of the name is.
fn point_of(text: &[u8]) -> Option<usize>
{
    let begin = begin_of_name(text);
    return text.iter().rposition(|byte| return *byte == b'.').filter(|point| return *point >= begin);
}

/// `FileNameGetBase(path, with_extension)`
fn base(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    let end = if machine.given_whole_or(given, 1, 1)? == 0 { point_of(&text).unwrap_or(text.len()) } else { text.len() };
    return machine.made(text.get(begin_of_name(&text)..end).unwrap_or_default());
}

/// `FileNameGetPath(path, with_slash)`
fn path(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    let begin = begin_of_name(&text);
    let end = if machine.given_whole_or(given, 1, 1)? == 0 { begin.saturating_sub(1) } else { begin };
    return machine.made(text.get(..end).unwrap_or_default());
}

fn extension(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let text = machine.given_text(given, 0)?;
    return machine.made(point_of(&text).and_then(|point| return text.get(point..)).unwrap_or_default());
}

fn with_extension(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [text, extension] = [machine.given_text(given, 0)?, machine.given_text(given, 1)?];
    let stem = text.get(..point_of(&text).unwrap_or(text.len())).unwrap_or_default();
    let point: &[u8] = if extension.is_empty() || extension.starts_with(b".") { b"" } else { b"." };
    return machine.made([stem, point, &extension].concat());
}
