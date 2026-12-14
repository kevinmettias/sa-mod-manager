//! Files the operating system added to a package (folder settings, thumbnails, macOS forks), never content.


/// Filesystem metadata a package happens to carry (Windows folder settings,
/// thumbnails, macOS markers). Never payload and never documentation.
pub(crate) fn is_system_metadata_name(name: &str) -> bool
{
    let lower = name.trim().to_ascii_lowercase();
    return matches!(
        lower.as_str(),
        "desktop.ini" | "thumbs.db" | ".ds_store" | ".gitkeep" | ".keep"
    );
}

/// Whether a package path is something the operating system added rather than
/// the mod's author: anything under a macOS `__MACOSX/` resource-fork folder,
/// an AppleDouble `._name` file, a Finder custom folder icon (`Icon` and a
/// carriage return, a name Windows cannot even create), or folder metadata
/// ([`is_system_metadata_name`]). None of it is ever content, documentation or
/// a setting, whatever its extension (`._speed.cs` is not a CLEO script).
pub(crate) fn is_os_metadata_path(path: &str) -> bool
{
    let normalized = path.replace('\\', "/");
    let segments: Vec<&str> = normalized.split('/').filter(|segment| !segment.is_empty()).collect();
    if segments.iter().any(|segment| segment.eq_ignore_ascii_case("__MACOSX"))
    {
        return true;
    }
    return segments
        .last()
        .is_some_and(|name| {
            return name.starts_with("._") || *name == "Icon\r" || is_system_metadata_name(name);
        });
}
