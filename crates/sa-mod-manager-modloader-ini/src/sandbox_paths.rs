//! Where a target sits in a loader's per-mod sandbox: its mod folder, the reserved folders, and the virtual asset it resolves to.
//! Loader folder words, archive extensions and streamed extensions come from package data.

pub const SANDBOXED_ASSET_MIN_SEGMENTS: usize = 2;

fn is_loader_segment(segment: &str, loader_words: &[String]) -> bool
{
    let lower = segment.to_ascii_lowercase();
    return loader_words
        .iter()
        .any(|word| return word.eq_ignore_ascii_case(&lower));
}

/// Loader-reserved folder names inside a loader root — its own state, never a
/// user mod. Dot-prefixed entries are skipped by the loader's scan, so a folder
/// like `.data` or `.profiles` must never be treated as a mod.
pub fn is_reserved_sandbox_folder(folder: &str) -> bool
{
    return folder.starts_with('.') || folder == "(root)";
}

/// Reduce a target to the virtual asset the loader resolves it to, so two mods
/// in different sandbox folders can be compared. Strips the loader folder and
/// any archive-container segment. Streamed assets are keyed by base name;
/// everything else keeps its relative path.
pub fn sandbox_virtual_asset_for(
    target: &str,
    loader_words: &[String],
    archive_extensions: &[String],
    streamed_extensions: &[String],
) -> Option<String>
{
    let mut segments = target.split('/');
    let mut found_root = false;
    let mut rest: Vec<&str> = Vec::new();
    for segment in segments.by_ref()
    {
        if !found_root
        {
            if is_loader_segment(segment, loader_words)
            {
                found_root = true;
            }
            continue;
        }
        rest.push(segment);
    }
    if !found_root || rest.len() < SANDBOXED_ASSET_MIN_SEGMENTS
    {
        return None;
    }
    let tail: Vec<&str> = rest
        .iter()
        .skip(1)
        .copied()
        .filter(|segment| {
            let lower = segment.to_ascii_lowercase();
            return !archive_extensions.iter().any(|extension| {
                let extension = extension.trim_start_matches('.').to_ascii_lowercase();
                return !extension.is_empty() && lower.ends_with(&format!(".{extension}"));
            });
        })
        .collect();
    let name = tail.last()?.to_ascii_lowercase();
    if name.is_empty()
    {
        return None;
    }
    let streamed = streamed_extensions.iter().any(|extension| {
        let extension = extension.trim_start_matches('.').to_ascii_lowercase();
        return !extension.is_empty() && name.ends_with(&format!(".{extension}"));
    });
    return if streamed
    {
        Some(name)
    }
    else
    {
        Some(tail.join("/").to_ascii_lowercase())
    };
}
