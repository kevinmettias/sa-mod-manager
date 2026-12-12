use crate::prelude::*;

/// A managed profile folder is named `<prefix>_<profile>`; the prefix is five
/// bytes and the path has a root plus one component.
const MANAGED_PREFIX_BYTES: usize = 5;

/// Stale manager-owned `[Profiles.SAMM_*]` sections and an active profile that
/// no longer exists. Pruning is an ini edit, so the caller journals the write.
#[derive(Clone, Debug, Default)]
pub(crate) struct ModloaderPrune
{
    pub(crate) rendered: Option<String>,
    pub(crate) removed_profiles: Vec<String>,
    pub(crate) reset_active_profile: bool,
}

pub(crate) fn prune_stale_managed_profiles(game_root: &Path) -> Result<ModloaderPrune, AppError>
{
    let mut result = ModloaderPrune::default();
    let ini_path = game_root.join("modloader").join("modloader.ini");
    let Ok(text) = fs::read_to_string(&ini_path) else {
        return Ok(result);
    };
    let existing: BTreeSet<String> = fs::read_dir(state_directory(game_root).join("profiles"))
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter_map(|entry| {
                    let name = entry.file_name().to_string_lossy().to_string();
                    name.strip_suffix(".json").map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();

    let mut out: Vec<String> = Vec::new();
    let mut skipping = false;
    let mut removed: BTreeSet<String> = BTreeSet::new();
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(section) = managed_section(trimmed)
        {
            let profile = &section[MANAGED_PREFIX_BYTES..];
            if !existing.contains(profile)
            {
                removed.insert(section.to_string());
                skipping = true;
                continue;
            }
        }
        if skipping
        {
            continue;
        }
        if let Some(profile) = managed_active_profile(trimmed)
        {
            if !existing.contains(profile)
            {
                out.push("Profile = Default".to_string());
                result.reset_active_profile = true;
                continue;
            }
        }
        out.push(line.to_string());
    }
    if removed.is_empty() && !result.reset_active_profile
    {
        return Ok(result);
    }
    result.removed_profiles = removed.into_iter().collect();
    let mut rendered = out.join("\n");
    rendered.push('\n');
    result.rendered = Some(rendered);
    return Ok(result);
}

/// The `samm_<name>` component a managed `[Profiles...]` section names.
fn managed_section(line: &str) -> Option<&str>
{
    if !(line.starts_with('[') && line.ends_with(']'))
    {
        return None;
    }
    let inner = &line[1..line.len() - 1];
    let mut parts = inner.split('.');
    let root = parts.next()?;
    let profile = parts.next()?;
    if !root.eq_ignore_ascii_case("Profiles")
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || !profile.to_ascii_lowercase().starts_with("samm_")
    {
        return None;
    }
    return Some(profile);
}

/// The profile a `Profile = samm_<name>` line activates.
fn managed_active_profile(line: &str) -> Option<&str>
{
    let (key, value) = line.split_once('=')?;
    if !key.trim().eq_ignore_ascii_case("Profile")
    {
        return None;
    }
    // ModLoader writes inline `; comments` after values.
    let value = value.split(';').next().unwrap_or(value).trim();
    if !value.to_ascii_lowercase().starts_with("samm_")
    {
        return None;
    }
    return Some(&value[MANAGED_PREFIX_BYTES..]);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn prunes_only_sections_for_missing_profiles()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modloader-prune-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let ini = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(ini.parent().fixture("parent")).fixture("create fixture");
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create fixture");
        fs::write(state_directory(&root).join("profiles").join("keep.json"), "{}")
            .fixture("write fixture");
        fs::write(
            &ini,
            "[Folder.Config]\nProfile = SAMM_gone\n\n[Profiles.SAMM_keep.Priority]\nA = 1\n\n[Profiles.SAMM_gone.Priority]\nB = 2\n",
        )
        .fixture("write fixture");

        let result = prune_stale_managed_profiles(&root).fixture("prune");
        let rendered = result.rendered.fixture("changed");
        assert!(rendered.contains("Profiles.SAMM_keep.Priority"));
        assert!(!rendered.contains("SAMM_gone.Priority"));
        assert!(rendered.contains("Profile = Default"));
        assert!(result.reset_active_profile);
        assert_eq!(result.removed_profiles, vec!["SAMM_gone".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
