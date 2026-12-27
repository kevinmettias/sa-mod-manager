//! External-tool steps of two enabled mods that name the same package-relative path.

use super::{Serialize, Path, AppError, state_directory, read_profile_json, BTreeMap, ManualPayload, read_mod_config_json, BTreeSet, is_uninstall_path, normalize_path, MIN_PROVIDERS_FOR_CONFLICT};

/// Two enabled mods whose external-tool steps name the same package-relative
/// path are alternatives in practice: applying both writes the same
/// destination twice, and the manager cannot materialize either step, so it
/// must at least report the choice.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ManualStepCollision
{
    pub(crate) path: String,
    pub(crate) providers: Vec<String>,
}

pub(crate) fn collect_manual_step_collisions(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<ManualStepCollision>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&path)?;
    profile.mods.retain(|entry| entry.enabled);
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let mut owned: BTreeMap<String, Vec<ManualPayload>> = BTreeMap::new();
    for entry in &profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        owned.insert(config.id.clone(), config.manual_payloads.clone());
    }
    let mods: Vec<(String, &[ManualPayload])> = owned
        .iter()
        .map(|(id, payloads)| (id.clone(), payloads.as_slice()))
        .collect();
    let context = crate::game::GameContext::resolve(game_root);
    return Ok(manual_step_collisions_from(&mods, &context));
}

pub(in crate::workspace::compat) fn manual_step_collisions_from(
    mods: &[(String, &[ManualPayload])],
    context: &crate::game::GameContext,
) -> Vec<ManualStepCollision>
{
    let mut owners: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
    for (id, payloads) in mods
    {
        for payload in *payloads
        {
            // Save data goes to the user's save folder; two mods shipping a
            // save are alternatives, but they are not applied anywhere. An
            // uninstaller is a removal step, and unrelated mods often give
            // theirs the same name; a shared name is not a shared target.
            // The path test also covers payloads imported before the tool was
            // classified as `uninstall`.
            let removal_step =
                payload.tool == "uninstall" || is_uninstall_path(&payload.path);
            // An installer package is named by its author (often `Install`);
            // where it writes is in its own manifest, and those targets are
            // compared on their own, so a shared package name is no collision.
            let is_installer_package = context.is_installer_package_path(&payload.path);
            // condition-shape: allow: the three operands enumerate the payload kinds this check has no target for; the enumeration is the definition
            if payload.tool == "game saves" || removal_step || is_installer_package
            {
                continue;
            }
            let path = normalize_path(&payload.path);
            if path.is_empty()
            {
                continue;
            }
            let entry = owners
                .entry(path.to_ascii_lowercase())
                .or_insert_with(|| (path, BTreeSet::new()));
            entry.1.insert(id.clone());
        }
    }
    let mut collisions: Vec<ManualStepCollision> = owners
        .into_values()
        .filter(|(_, ids)| ids.len() >= MIN_PROVIDERS_FOR_CONFLICT)
        .map(|(path, ids)| ManualStepCollision {
            path,
            providers: ids.into_iter().collect(),
        })
        .collect();
    collisions.sort_by(|left, right| left.path.cmp(&right.path));
    return collisions;
}
