//! Structural verification of an archive that reports every problem rather than stopping at the first.

use super::{Serialize, Path, AppError, read_directory_lenient};

/// Structural verification of a VER2 archive: bounds, names, duplicate names
/// and overlapping data ranges.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgVerification
{
    pub(crate) file: String,
    pub(crate) file_bytes: u64,
    pub(crate) entries: usize,
    pub(crate) valid: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) out_of_bounds: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) empty_names: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) duplicate_names: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) overlaps: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

/// Verify every structural invariant the manager relies on before it will
/// transform an archive. Unlike a transformation, this reports all problems
/// rather than refusing at the first one.
pub(crate) fn verify_img_archive(path: &Path) -> Result<ImgVerification, AppError>
{
    let (file_bytes, entries) = read_directory_lenient(path)?;
    let mut out_of_bounds = Vec::new();
    let mut empty_names = Vec::new();
    let mut ranges = Vec::new();
    for (index, entry) in entries.iter().enumerate()
    {
        if entry.name.is_empty()
        {
            empty_names.push(index);
        }
        let end = entry.data_offset().saturating_add(entry.bytes());
        if end > file_bytes
        {
            out_of_bounds.push(format!(
                "{}: {}..{} exceeds {file_bytes}",
                entry.name,
                entry.data_offset(),
                end
            ));
        }
        if entry.bytes() > 0
        {
            ranges.push((
                entry.data_offset(),
                end,
                entry.name.clone(),
                index,
            ));
        }
    }
    let mut counted = std::collections::BTreeMap::<String, Vec<String>>::new();
    for entry in &entries
    {
        counted
            .entry(entry.name.to_ascii_lowercase())
            .or_default()
            .push(entry.name.clone());
    }
    let duplicate_names = counted
        .into_iter()
        .filter(|(_, names)| names.len() > 1)
        .map(|(_, names)| names.join(", "))
        .collect::<Vec<_>>();
    ranges.sort_by_key(|(start, end, _, index)| (*start, *end, *index));
    let mut overlaps = Vec::new();
    let mut previous: Option<(u64, String)> = None;
    for (start, end, name, _) in ranges
    {
        if let Some((previous_end, previous_name)) = &previous
            && start < *previous_end
        {
            overlaps.push(format!(
                "`{name}` starts at {start}, inside `{previous_name}` ending at {previous_end}"
            ));
        }
        if previous
            .as_ref()
            .map(|(previous_end, _)| end > *previous_end)
            .unwrap_or(true)
        {
            previous = Some((end, name));
        }
    }
    let valid = out_of_bounds.is_empty()
        && empty_names.is_empty()
        && duplicate_names.is_empty()
        && overlaps.is_empty();
    let mut notes = Vec::new();
    if entries.is_empty()
    {
        notes.push("archive has no entries".to_string());
    }
    notes.push(
        "VER2 does not record an unpadded length; each entry's sector range is its identity"
            .to_string(),
    );
    return Ok(ImgVerification {
        file: path.display().to_string(),
        file_bytes,
        entries: entries.len(),
        valid,
        out_of_bounds,
        empty_names,
        duplicate_names,
        overlaps,
        notes,
    });
}
