//! Where a target sits in `ModLoader`'s per-mod sandbox: its mod folder, the reserved folders, and the virtual asset it resolves to.

pub(in crate::planning::content) const SANDBOXED_ASSET_MIN_SEGMENTS: usize = 2;

/// The ModLoader mod folder a target lives in: the segment right after a
/// `modloader` path segment (e.g. `modloader/ImVehFt/x.dff` → `ImVehFt`).
/// Falls back to `(root)` when a modloader target has no named subfolder.
pub(in crate::planning::content) fn modloader_folder(target: &str) -> String
{
    let mut segments = target.split('/');
    while let Some(segment) = segments.next()
    {
        if segment.eq_ignore_ascii_case("modloader")
        {
            return segments.next().unwrap_or("(root)").to_string();
        }
    }
    return "(root)".to_string();
}

/// ModLoader-reserved folder names inside `modloader/` — its own state, never a
/// user mod. Dot-prefixed entries are skipped by ModLoader's own scan, so a
/// folder like `.data` or `.profiles` must never be treated as a mod.
pub(in crate::planning::content) fn is_reserved_modloader_folder(folder: &str) -> bool
{
    return folder.starts_with('.') || folder == "(root)";
}

/// Reduce a ModLoader target to the virtual asset ModLoader actually resolves it
/// to, so two mods in different sandbox folders can be compared. Strips the
/// `modloader/<folder>/` prefix and any `*.img` archive-container segment
/// (loose `infernus.dff` and `gta3.img/infernus.dff` inject the same resource).
/// Streamed model/texture/collision/anim assets are keyed by base name, since
/// ModLoader streams those by resource name regardless of subfolder; everything
/// else keeps its relative path to avoid false collisions on generic names.
pub(crate) fn modloader_virtual_asset(target: &str) -> Option<String>
{
    let mut segments = target.split('/');
    // Advance to the segment right after the `modloader` root segment.
    let mut found_root = false;
    let mut rest: Vec<&str> = Vec::new();
    for segment in segments.by_ref()
    {
        if !found_root
        {
            if segment.eq_ignore_ascii_case("modloader")
            {
                found_root = true;
            }
            continue;
        }
        rest.push(segment);
    }
    if !found_root || rest.len() < SANDBOXED_ASSET_MIN_SEGMENTS
    {
        // Not under a named sandbox folder (rest = [folder, file...]) — nothing
        // to compare across mods.
        return None;
    }
    // Drop the sandbox folder itself, then any archive-container segments.
    let tail: Vec<&str> = rest
        .iter()
        .skip(1)
        .copied()
        .filter(|segment| !segment.to_ascii_lowercase().ends_with(".img"))
        .collect();
    let name = tail.last()?.to_ascii_lowercase();
    if name.is_empty()
    {
        return None;
    }
    return if is_streamed_by_name(&name)
    {
        Some(name)
    }
    else
    {
        Some(tail.join("/").to_ascii_lowercase())
    };
}

/// Whether a file name is a streamed asset ModLoader resolves by resource name
/// (so its subfolder is irrelevant to conflicts).
pub(in crate::planning::content) fn is_streamed_by_name(name: &str) -> bool
{
    return [".dff", ".txd", ".col", ".ifp"]
        .iter()
        .any(|ext| name.ends_with(ext));
}

/// The sandbox folder an install-root target lands in: the segment right after
/// the `modloader` segment (e.g. `modloader/vehicle/gta3.img` → `vehicle`).
/// Returns `None` for a target not inside a named `modloader/<folder>`, or one
/// under a reserved dot-folder (`.data`, `.profiles`) ModLoader would never treat
/// as a mod — so we never write priority/ignore entries for those.
pub(crate) fn modloader_folder_from_target(target: &str) -> Option<String>
{
    let mut segments = target.split('/').filter(|segment| !segment.is_empty());
    let mut found_root = false;
    for segment in segments.by_ref()
    {
        if segment.eq_ignore_ascii_case("modloader")
        {
            found_root = true;
            break;
        }
    }
    if !found_root
    {
        return None;
    }
    let folder = segments.next()?.to_string();
    if is_reserved_modloader_folder(&folder)
    {
        return None;
    }
    return Some(folder);
}
