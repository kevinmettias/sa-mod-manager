//! Fluffy Manager's installed.ini: the per-mod record, its parser, and refusal of Mod Organizer 2 modlists.

use crate::prelude::AppError;
use serde::Serialize;
use std::path::Path;

/// One mod recorded in Fluffy Manager's `installed.ini`.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ForeignInstalledMod
{
    /// The `[Section]` label the manager used for the mod.
    pub(crate) section: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    /// `invalidate`, `replace`, … as the manager wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) install_type: Option<String>,
    /// Game-relative paths the mod installed, verbatim (RE Engine mod files can
    /// carry numeric name suffixes; those are part of the file name).
    pub(crate) files: Vec<String>,
}

/// Parse Fluffy Manager's `installed.ini`: `[Section]` per mod, `ModName`,
/// `installtype` and repeated `file=` lines. Unknown keys are ignored so a
/// newer manager version still reads. A UTF-8 BOM is dropped: it would
/// otherwise attach itself to the first section header.
pub(crate) fn parse_installed_ini(text: &str) -> Vec<ForeignInstalledMod>
{
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut mods: Vec<ForeignInstalledMod> = Vec::new();
    let mut current: Option<ForeignInstalledMod> = None;
    for raw in text.lines()
    {
        let line = raw.trim();
        if is_foreign_comment_or_blank(line)
        {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']'))
        {
            if let Some(finished) = current.take()
            {
                mods.push(finished);
            }
            current = Some(ForeignInstalledMod {
                section: section.trim().to_string(),
                name: None,
                install_type: None,
                files: Vec::new(),
            });
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some(active) = current.as_mut() else {
            continue;
        };
        let value = value.trim();
        // dispatch-table: allow: external manager ini field names
        match key.trim().to_ascii_lowercase().as_str()
        {
            "modname" => active.name = Some(value.to_string()),
            "installtype" => active.install_type = Some(value.to_string()),
            "file" if !value.is_empty() => active.files.push(value.to_string()),
            _ => {}
        }
    }
    if let Some(finished) = current
    {
        mods.push(finished);
    }
    return mods;
}

/// Read and parse a Fluffy Manager `installed.ini`. It is another program's
/// file, read in whatever encoding it was saved in (UTF-8, UTF-16 with a byte
/// order mark, or the Windows code page), not as one of our UTF-8 control
/// files. A Mod Organizer modlist is refused with the command that does read
/// it: parsing it as an ini would otherwise yield an empty, silently wrong
/// state.
pub(crate) fn read_installed_ini(path: &Path) -> Result<Vec<ForeignInstalledMod>, AppError>
{
    let (text, _encoding) =
        crate::prelude::read_text_any_encoding_capped(path, crate::prelude::MAX_CONTROL_FILE_BYTES)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if is_mod_organizer_list_shaped(text)
    {
        return Err(AppError::Usage(format!(
            "`{}` is a Mod Organizer 2 modlist, not Fluffy Manager's installed.ini; import it with `load-order <profile> --import-list \"{}\" --mo2 --apply-activation`",
            path.display(),
            path.display()
        )));
    }
    return Ok(parse_installed_ini(text));
}

/// A Mod Organizer 2 `modlist.txt` is recognizable by its first content line:
/// a `#` header comment is followed by `+`, `-` or `*` entries. Fluffy's
/// `installed.ini` always begins with a `[Section]` header instead.
fn is_mod_organizer_list_shaped(text: &str) -> bool
{
    for line in text.lines()
    {
        let line = line.trim();
        if is_foreign_comment_or_blank(line)
        {
            continue;
        }
        return line.starts_with('+') || line.starts_with('-') || line.starts_with('*');
    }
    return false;
}

fn is_foreign_comment_or_blank(line: &str) -> bool
{
    return line.is_empty() || line.starts_with(';') || line.starts_with('#');
}
