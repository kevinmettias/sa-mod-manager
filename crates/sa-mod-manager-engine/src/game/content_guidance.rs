//! Package-driven content guidance: how an add-on pack's archive names its pack folder.

use crate::capabilities::package_store::AddonPacksSpec;

/// Path-part counts used to find a folder two or three levels up.
pub(super) const TWO_PARTS: usize = 2;

pub(super) const THREE_PARTS: usize = 3;

/// The pack a package file belongs to, when the file is a pack's archive:
/// `<pack>/<archive>`, or the same inside the folder the game keeps its packs
/// in. A placeholder folder (`Files/<archive>`) names no pack, so it gets no
/// registration guidance.
pub(super) fn addon_package_folder(path: &str, packs: &AddonPacksSpec) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let archive = parts.last()?;
    if !archive.eq_ignore_ascii_case(&packs.archive)
    {
        return None;
    }
    let folder = parts.get(parts.len().checked_sub(TWO_PARTS)?)?;
    let packs_folder = packs.official_folder.rsplit('/').next().unwrap_or_default();
    let is_placeholder = folder.eq_ignore_ascii_case(packs_folder)
        || packs
            .placeholder_folders
            .iter()
            .any(|placeholder| return folder.eq_ignore_ascii_case(placeholder));
    if is_placeholder
    {
        return None;
    }
    let is_under_packs_folder = parts
        .len()
        .checked_sub(THREE_PARTS)
        .and_then(|index| parts.get(index))
        .is_some_and(|parent| parent.eq_ignore_ascii_case(packs_folder));
    if parts.len() == TWO_PARTS || is_under_packs_folder
    {
        return Some(folder.to_string());
    }
    return None;
}
