//! Per-profile identity-root overrides that point a matched mod at the live folder it was found in.

use super::{AppError, live_folder, Path, AdoptCandidate, AdoptRoots, ProfileModEntry, BTreeMap, read_mod_config_json, ModInstallRootJson, normalize_path};

pub(super) fn adopt_existing_matched(request: AdoptMatchRequest<'_>) -> Result<Option<()>, AppError>
{
    let path = request.state.join("mods").join(request.id).join("mod.json");
    let live_folder_value = live_folder(request.candidate, &request.roots);
    let overrides = identity_root_overrides(&path, &live_folder_value)?;
    if overrides.is_empty()
    {
        return Ok(None);
    }
    if try_apply_identity_overrides(request.entries, request.id, &overrides)
    {
        return Ok(Some(()));
    }
    return Ok(None);
}

/// Give an already-matched profile entry an identity-root override, when its
/// recorded roots do not already own the live folder. `None` means nothing was
/// adopted (no override applies, or the entry already had it).
pub(super) struct AdoptMatchRequest<'a>
{
    pub(super) state: &'a Path,
    pub(super) candidate: &'a AdoptCandidate,
    pub(super) id: &'a str,
    pub(super) roots: AdoptRoots,
    pub(super) entries: &'a mut [ProfileModEntry],
}

/// Per-profile root overrides that make a matched mod's payload live in the
/// game-relative folder it was matched to (`wanted`, from `live_folder`), when
/// none of its roots targets that folder. Empty when the mod already owns it or
/// has no enabled roots.
pub(super) fn identity_root_overrides(
    config_path: &Path,
    wanted: &str,
) -> Result<BTreeMap<String, String>, AppError>
{
    let config = read_mod_config_json(config_path)?;
    let wanted = wanted.to_string();
    let roots: Vec<&ModInstallRootJson> = config
        .install_roots
        .iter()
        .filter(|root| root.enabled)
        .collect();
    if roots.is_empty()
    {
        return Ok(BTreeMap::new());
    }
    if roots
        .iter()
        .any(|root| normalize_path(&root.target).eq_ignore_ascii_case(&wanted))
    {
        return Ok(BTreeMap::new());
    }
    let mut overrides = BTreeMap::new();
    for root in roots
    {
        overrides.insert(root.source.clone(), wanted.clone());
    }
    return Ok(overrides);
}

/// Apply identity-root overrides to an existing profile entry; returns whether
/// anything changed (an already-overridden entry is an idempotent skip).
pub(super) fn try_apply_identity_overrides(
    entries: &mut [ProfileModEntry],
    id: &str,
    overrides: &BTreeMap<String, String>,
) -> bool
{
    let Some(entry) = entries
        .iter_mut()
        .find(|entry| entry.id.eq_ignore_ascii_case(id))
    else {
        return false;
    };
    let mut changed = false;
    for (source, target) in overrides
    {
        let root_override = entry.root_overrides.entry(source.clone()).or_default();
        if root_override.target.as_deref() != Some(target.as_str())
        {
            root_override.target = Some(target.clone());
            changed = true;
        }
    }
    return changed;
}
