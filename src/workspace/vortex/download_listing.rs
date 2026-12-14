//! Enumerates the archives in the Vortex downloads tree, bucket by bucket.

use super::{VortexDownload, AppError, vortex_downloads_root, Path, fs, OsStr, parse_vortex_file_name};

/// Whether the Vortex downloads listing includes site-extension archives.
#[derive(Clone, Copy)]
pub(super) enum ExtensionFilter
{
    Include,
    Exclude,
}

impl ExtensionFilter
{
    pub(super) fn is_inclusive(self) -> bool
    {
        return matches!(self, ExtensionFilter::Include);
    }
}

/// Enumerate archives in the Vortex downloads tree. `site` holds Vortex
/// extensions, not game mods, and is skipped unless explicitly requested.
pub(crate) fn list_vortex_downloads(
    include_extensions: bool,
) -> Result<Vec<VortexDownload>, AppError>
{
    let Some(root) = vortex_downloads_root()
    else
    {
        return Ok(Vec::new());
    };
    return list_vortex_downloads_from(
        &root,
        if include_extensions
        {
            ExtensionFilter::Include
        }
        else
        {
            ExtensionFilter::Exclude
        },
    );
}

pub(super) fn list_vortex_downloads_from(
    root: &Path,
    extensions: ExtensionFilter,
) -> Result<Vec<VortexDownload>, AppError>
{
    let include_extensions = extensions.is_inclusive();
    if !root.is_dir()
    {
        return Ok(Vec::new());
    }
    let mut downloads = Vec::new();
    for entry in fs::read_dir(root)?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_file()
        {
            if let Some(download) = vortex_download_from_file("", &path)
            {
                downloads.push(download);
            }
            continue;
        }
        let Some(game_id) = path.file_name().and_then(OsStr::to_str).map(str::to_string)
        else
        {
            continue;
        };
        if game_id.eq_ignore_ascii_case("site") && !include_extensions
        {
            continue;
        }
        for file in fs::read_dir(&path)?
        {
            let file = file?;
            if !file.path().is_file()
            {
                continue;
            }
            if let Some(download) = vortex_download_from_file(&game_id, &file.path())
            {
                downloads.push(download);
            }
        }
    }
    downloads.sort_by(|left, right| {
        left.game_id
            .cmp(&right.game_id)
            .then_with(|| left.display_name.cmp(&right.display_name))
            .then_with(|| left.file_name.cmp(&right.file_name))
    });
    return Ok(downloads);
}

pub(super) fn vortex_download_from_file(game_id: &str, path: &Path) -> Option<VortexDownload>
{
    let file_name = path.file_name()?.to_str()?.to_string();
    if !is_vortex_archive(&file_name)
    {
        return None;
    }
    let bytes = fs::metadata(path).ok()?.len();
    let parsed = parse_vortex_file_name(&file_name);
    return Some(VortexDownload {
        game_id: game_id.to_string(),
        file_name,
        path: path.display().to_string(),
        bytes,
        display_name: parsed.display_name,
        version: parsed.version,
        nexus_mod_id: parsed.nexus_mod_id,
        nexus_domain: None,
        page_url: None,
    });
}

pub(super) fn is_vortex_archive(file_name: &str) -> bool
{
    let lower = file_name.to_ascii_lowercase();
    return [
        ".zip", ".7z", ".rar", ".tar", ".tar.gz", ".tgz", ".tar.bz2", ".tbz2", ".tar.xz",
        ".txz",
    ]
    .iter()
    .any(|extension| lower.ends_with(extension));
}
