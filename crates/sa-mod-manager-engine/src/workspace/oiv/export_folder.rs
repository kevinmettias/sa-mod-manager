//! Which output folders an export may replace, refused before anything in them is deleted.

use super::{Path, AppError, fs};

/// What an export writes into its output folder.
pub(super) const EXPORT_ENTRIES: [&str; 4] = ["files", "assembly.xml", "plan.json", "README.txt"];

/// An export replaces its output folder, so the folder must be new, empty or
/// a previous export: anything else there (the game folder, a Desktop, a
/// folder holding the mod's own source) is refused before anything is
/// deleted.
pub(super) fn ensure_replaceable_export_folder(output: &Path, source_dir: &Path) -> Result<(), AppError>
{
    if !output.exists()
    {
        return Ok(());
    }
    if !output.is_dir()
    {
        return Err(AppError::Usage(format!("{} is a file, not an export folder", output.display())));
    }
    if let (Ok(output), Ok(source)) = (output.canonicalize(), source_dir.canonicalize())
        && source.starts_with(&output)
    {
        return Err(AppError::Usage(format!(
            "{} holds the source being exported; choose another output folder",
            output.display()
        )));
    }
    let mut empty = true;
    for entry in fs::read_dir(output)?
    {
        empty = false;
        let name = entry?.file_name().to_string_lossy().to_string();
        if !EXPORT_ENTRIES.iter().any(|export_entry| export_entry.eq_ignore_ascii_case(&name))
        {
            return Err(AppError::Usage(format!(
                "{} holds `{name}`, which an export did not write; choose an empty or new output folder",
                output.display()
            )));
        }
    }
    // Sharing a name with what an export writes is not having been written by
    // one: the owner's own `files` folder would otherwise be deleted whole.
    // Every export writes its assembly.xml.
    // condition-operand: allow: the operand is one yes-or-no question about the path or state it names; a predicate would hold the identical chain one call away from the reader
    if !empty && !output.join("assembly.xml").is_file()
    {
        return Err(AppError::Usage(format!(
            "{} was not written by an export (it has no assembly.xml); choose an empty or new output folder",
            output.display()
        )));
    }
    return Ok(());
}
