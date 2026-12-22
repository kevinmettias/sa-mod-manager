//! How each base game file enters an environment: block clone, hardlink or copy, and which files are left out.

use crate::model::CowEntryKind;
use super::{log_debug, Path, AppError, ErrorContext, fs, is_cloneable_file_block, sha256_file, copy_file_atomic, entry_key, CowEntry, relative_string, modified_unix};

/// Only assets at least this large are hardlinked into an environment.
pub(super) const HARDLINK_MIN_BYTES: u64 = 1_048_576;

pub(super) fn place_base_file(
    source: &Path,
    destination: &Path,
    relative: &Path,
    options: PlacementOptions,
) -> Result<(CowEntryKind, u64, Option<String>), AppError>
{
    let PlacementOptions {
        hardlink,
        hash_links,
        clone,
    } = options;
    if let Some(parent) = destination.parent()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("create directory {}", parent.display()))?;
    }
    let metadata = fs::metadata(source)
        .with_context(|| format!("read metadata {}", source.display()))?;
    let bytes = metadata.len();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if clone && should_link(relative, bytes) && is_cloneable_file_block(source, destination)
    {
        // Cloned extents are independent of the base file; a write through the
        // environment cannot reach the install.
        return Ok((CowEntryKind::Clone, bytes, None));
    }
    if hardlink && should_link(relative, bytes)
    {
        match fs::hard_link(source, destination)
        {
            Ok(()) =>
            {
                // Opt-in: hash the shared file so a later in-place write is
                // detectable even though size/mtime/link count can be spoofed.
                let sha256 = hash_links.then(|| sha256_file(source).ok()).flatten();
                return Ok((CowEntryKind::Link, bytes, sha256));
            }
            Err(err) => {
                log_debug!(
                    "hardlink failed for {} ({err}); copying instead",
                    source.display()
                );
            }
        }
    }
    copy_file_atomic(source, destination)?;
    // Copies are ours; record strong identity so verification can detect an
    // in-place change independent of size/mtime.
    let sha256 = sha256_file(destination).ok();
    return Ok((CowEntryKind::Copy, bytes, sha256));
}

/// Whether a base file may be hardlinked, hash-checked, or block-cloned.
pub(super) struct PlacementOptions
{
    pub(super) hardlink: bool,
    pub(super) hash_links: bool,
    pub(super) clone: bool,
}

/// Only large, immutable game assets are hardlinked. Anything the game or the
/// manager may rewrite (executables, loaders, configs, data tables, logs) is a
/// real copy, so an in-place write cannot reach the base install.
pub(super) fn should_link(relative: &Path, bytes: u64) -> bool
{
    let extension = relative
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // Anything the game or a tool commonly rewrites stays a copy, even when
    // large (data tables, configs, executables, loaders, scripts).
    if matches!(
        extension.as_str(),
        "ini" | "cfg" | "dat" | "log" | "txt" | "json" | "xml" | "set" | "exe" | "dll" | "asi"
            | "cs" | "lua" | "b" | "md"
    )
    {
        return false;
    }
    if bytes >= HARDLINK_MIN_BYTES
    {
        return true;
    }
    return matches!(
        extension.as_str(),
        "img" | "txd" | "dff" | "ipl" | "ide" | "col" | "ifp" | "gxt" | "wav" | "mp3" | "ogg"
            | "rpf" | "vpp_pc" | "bnk" | "awc" | "wad" | "bsa"
    );
}

/// Base ModLoader folders not requested by the profile are left out of the
/// environment; the profile's overlay supplies its own folders. `.data`,
/// `.profiles` and files directly under `modloader` (the ini) are kept. Names
/// compare as the file system does, so a `ModLoader` folder is the same one.
pub(super) fn is_skipping_base_modloader(relative: &Path) -> bool
{
    let mut parts = relative.components();
    let Some(first) = parts.next() else {
        return false;
    };
    if !crate::constants::is_loader_folder_word(&first.as_os_str().to_string_lossy())
    {
        return false;
    }
    let Some(second) = parts.next() else {
        return false;
    };
    let name = second.as_os_str().to_string_lossy();
    if name.eq_ignore_ascii_case(".data") || name.eq_ignore_ascii_case(".profiles")
    {
        return false;
    }
    return parts.next().is_some();
}

/// A game-relative path compared the way the file system does: separators
/// unified and case folded.
pub(super) fn base_relative_key(relative: &Path) -> String
{
    return entry_key(&relative.to_string_lossy());
}

pub(super) fn base_entry(
    relative: &Path,
    facts: BaseEntryFacts<'_>,
) -> CowEntry
{
    let BaseEntryFacts {
        kind,
        bytes,
        metadata,
        nlink,
    } = facts;
    return CowEntry {
        path: relative_string(relative),
        kind,
        bytes,
        modified_unix: modified_unix(metadata),
        nlink,
        sha256: None,
        mod_id: None,
    };
}

/// Facts about one placed base file.
pub(super) struct BaseEntryFacts<'a>
{
    pub(super) kind: CowEntryKind,
    pub(super) bytes: u64,
    pub(super) metadata: &'a fs::Metadata,
    pub(super) nlink: Option<u64>,
}
