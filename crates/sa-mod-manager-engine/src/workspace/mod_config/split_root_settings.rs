//! Carrying profile root switches from a root a re-import split onto its parts.

use super::{Path, AppError, fs, state_directory, BTreeSet, OsStr, read_profile_json, is_same_game_path, write_profile_json_file, ProfileModEntry, ProfileRootOverride};

pub(in crate::workspace) fn carry_split_root_settings(
    game_root: &Path,
    mod_id: &str,
    splits: &[(String, String)],
) -> Result<(), AppError>
{
    let Ok(entries) = fs::read_dir(state_directory(game_root).join("profiles")) else {
        return Ok(());
    };
    let wholes: BTreeSet<&str> = splits.iter().map(|(_, whole)| whole.as_str()).collect();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if path.extension().and_then(OsStr::to_str) != Some("json")
        {
            continue;
        }
        let Ok(mut profile) = read_profile_json(&path) else {
            continue;
        };
        let mut changed = false;
        for member in profile
            .mods
            .iter_mut()
            .filter(|member| member.id.eq_ignore_ascii_case(mod_id))
        {
            changed |= try_carry_split_into_member(member, splits);
            let before = member.root_overrides.len();
            member.root_overrides.retain(|key, setting| {
                return setting.target.is_some() || !wholes.iter().any(|whole| is_same_game_path(key, whole));
            });
            changed |= member.root_overrides.len() != before;
        }
        if changed
        {
            write_profile_json_file(&path, game_root, &profile)?;
        }
    }
    return Ok(());
}

/// A re-import that splits a root into parts (`models` out of the package
/// root) leaves each profile's setting for the previous root naming a root the
/// mod no longer has. Its switch moves to the parts that have no setting of
/// their own. A setting that also retargeted the root stays where it is (a
/// retarget does not carry to parts), so preflight still names it.
/// Copy a whole root's recorded on/off choice onto each part that replaced it.
/// Returns whether a part received one: the profile must then be written,
/// even when the whole root's setting stays (it also retargeted the root).
pub(super) fn try_carry_split_into_member(member: &mut ProfileModEntry, splits: &[(String, String)]) -> bool
{
    let mut carried = false;
    for (part, whole) in splits
    {
        let Some(enabled) = ProfileRootOverride::for_root(&member.root_overrides, whole)
            .and_then(|setting| setting.enabled)
        else
        {
            continue;
        };
        if ProfileRootOverride::for_root(&member.root_overrides, part).is_none()
        {
            member.root_overrides.insert(
                part.clone(),
                ProfileRootOverride {
                    enabled: Some(enabled),
                    target: None,
                },
            );
            carried = true;
        }
    }
    return carried;
}
