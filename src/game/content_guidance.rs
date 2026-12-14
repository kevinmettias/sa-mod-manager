//! Adapter-owned content guidance: which hazard checks apply to an install and how GTA V add-on DLC packs must be registered.

use super::{GameAdapterId, Path};

/// Path-part counts used to find a folder two or three levels up.
pub(super) const TWO_PARTS: usize = 2;

pub(super) const THREE_PARTS: usize = 3;

pub(super) fn addon_package_reason(path: &str) -> Option<String>
{
    let folder = addon_package_folder(path)?;
    return Some(format!(
        "add-on DLC folder `{folder}`: copy it under mods/update/x64/dlcpacks/ (or insert `{folder}/dlc.rpf` with OpenIV), then add `<item>dlcpacks:/{folder}/</item>` to dlclist.xml with OpenIV"
    ));
}

/// Which catalog/hazard checks apply to a detected install: the SA runtime
/// catalog, GTA IV's content hazards, GTA V's, or the Saints Row ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContentHazardKind
{
    SaCatalog,
    GtaIv,
    GtaV,
    SaintsRow,
}

/// Adapter-owned content guidance that is not a catalog rule: GTA V add-on DLC
/// packages need registration in `dlclist.xml`, which other adapters have no
/// concept of.
impl GameAdapterId
{
    pub(crate) fn content_hazard_kind(self) -> ContentHazardKind
    {
        return match self
        {
            GameAdapterId::GtaSa => ContentHazardKind::SaCatalog,
            GameAdapterId::GtaIv => ContentHazardKind::GtaIv,
            GameAdapterId::GtaV => ContentHazardKind::GtaV,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                ContentHazardKind::SaintsRow
            }
        };
    }

    pub(crate) fn add_on_pack_registration_reason(self, path: &str) -> Option<String>
    {
        if !matches!(self, GameAdapterId::GtaV)
        {
            return None;
        }
        return addon_package_reason(path);
    }

    /// Whether `path` is an add-on pack the game loads only once `dlclist.xml`
    /// lists it. Copying its `dlc.rpf` into place does not list it, so that
    /// stays a manual step. A pack the install already ships under the name
    /// replaces an official pack, which the list names already.
    pub(crate) fn needs_pack_listing(self, game_root: &Path, path: &str) -> bool
    {
        if !matches!(self, GameAdapterId::GtaV)
        {
            return false;
        }
        let Some(folder) = addon_package_folder(path) else {
            return false;
        };
        return !game_root.join(GTA_V_OFFICIAL_PACKS).join(folder).is_dir();
    }
}

/// Where a GTA V install keeps its official DLC packs.
pub(super) const GTA_V_OFFICIAL_PACKS: &str = "update/x64/dlcpacks";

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
