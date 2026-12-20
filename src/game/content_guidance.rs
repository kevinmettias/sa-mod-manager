//! Package-driven content guidance: how an add-on DLC archive names its pack folder.

/// Path-part counts used to find a folder two or three levels up.
pub(super) const TWO_PARTS: usize = 2;

pub(super) const THREE_PARTS: usize = 3;

/// The dlc pack name of an add-on archive: `<name>/dlc.rpf` or
/// `.../dlcpacks/<name>/dlc.rpf`. A generic `Files/dlc.rpf` names no pack, so
/// it gets no registration guidance.
pub(super) fn addon_package_folder(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let archive = parts.last()?;
    if !archive.eq_ignore_ascii_case("dlc.rpf")
    {
        return None;
    }
    let folder = parts.get(parts.len().checked_sub(TWO_PARTS)?)?;
    let placeholders = ["files", "mods", "update", "x64", "dlcpacks"];
    if placeholders
        .iter()
        .any(|placeholder| folder.eq_ignore_ascii_case(placeholder))
    {
        return None;
    }
    let is_under_dlcpacks = parts
        .len()
        .checked_sub(THREE_PARTS)
        .and_then(|index| parts.get(index))
        .is_some_and(|parent| parent.eq_ignore_ascii_case("dlcpacks"));
    if parts.len() == TWO_PARTS || is_under_dlcpacks
    {
        return Some(folder.to_string());
    }
    return None;
}
