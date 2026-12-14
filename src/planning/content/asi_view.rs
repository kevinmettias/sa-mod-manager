//! The ASI viewer's model: plugins, loader and proxy DLLs, and other files.

use super::ContentEntry;

/// The ASI viewer's model: actual `.asi` plugins, the loader/proxy DLLs that
/// bootstrap them (Ultimate ASI Loader and friends), and anything else.
pub(crate) struct AsiView<'a>
{
    pub(crate) plugins: Vec<&'a ContentEntry>,
    pub(crate) loaders: Vec<&'a ContentEntry>,
    pub(crate) other: Vec<&'a ContentEntry>,
}

/// Sort ASI-category entries into plugins, loader/proxy DLLs, and other files.
pub(crate) fn asi_view<'a>(entries: &[&'a ContentEntry]) -> AsiView<'a>
{
    let mut plugins = Vec::new();
    let mut loaders = Vec::new();
    let mut other = Vec::new();
    for &entry in entries
    {
        if entry.target.to_ascii_lowercase().ends_with(".asi")
        {
            plugins.push(entry);
        }
        else if is_asi_loader(&entry.target)
        {
            loaders.push(entry);
        }
        else
        {
            other.push(entry);
        }
    }
    for bucket in [&mut plugins, &mut loaders, &mut other]
    {
        bucket.sort_by(|left, right| left.target.cmp(&right.target));
    }
    return AsiView {
        plugins,
        loaders,
        other,
    };
}

pub(super) const LOADERS: [&str; 8] = [
    "dinput8.dll",
    "dinput.dll",
    "vorbisfile.dll",
    "vorbishooked.dll",
    "dsound.dll",
    "d3d9.dll",
    "ddraw.dll",
    "dxwrapper.dll",
];

/// Known ASI loader / proxy DLL file names. These hook the game's startup to
/// load `.asi` plugins; normally exactly one should be present.
pub(super) fn is_asi_loader(target: &str) -> bool
{
    let name = target
        .rsplit('/')
        .next()
        .unwrap_or(target)
        .to_ascii_lowercase();
    return LOADERS.contains(&name.as_str());
}
