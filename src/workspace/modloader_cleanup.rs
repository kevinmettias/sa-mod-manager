use crate::prelude::*;

/// A managed profile folder is named `<prefix>_<profile>`; the prefix is five
/// bytes and the path has a root plus one component.
const MIN_PROFILE_PARTS: usize = 2;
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
        if trimmed.starts_with('[') && trimmed.ends_with(']')
        {
            let inner = &trimmed[1..trimmed.len() - 1];
            let parts: Vec<&str> = inner.split('.').collect();
            if parts.len() >= MIN_PROFILE_PARTS
                && parts[0].eq_ignore_ascii_case("Profiles")
                && parts[1].to_ascii_lowercase().starts_with("samm_")
            {
                let profile = parts[1][MANAGED_PREFIX_BYTES..].to_string();
                if !existing.contains(&profile)
                {
                    removed.insert(parts[1].to_string());
                    skipping = true;
                    continue;
                }
            }
        }
        if skipping
        {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=')
            && key.trim().eq_ignore_ascii_case("Profile")
        {
            // ModLoader writes inline `; comments` after values.
            let value = value.split(';').next().unwrap_or(value).trim();
            if value.to_ascii_lowercase().starts_with("samm_")
            {
                let profile = &value[MANAGED_PREFIX_BYTES..];
                if !existing.contains(profile)
                {
                    out.push("Profile = Default".to_string());
                    result.reset_active_profile = true;
                    continue;
                }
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
        fs::create_dir_all(ini.parent().expect("parent")).expect("create fixture");
        fs::create_dir_all(state_directory(&root).join("profiles")).expect("create fixture");
        fs::write(state_directory(&root).join("profiles").join("keep.json"), "{}")
            .expect("write fixture");
        fs::write(
            &ini,
            "[Folder.Config]\nProfile = SAMM_gone\n\n[Profiles.SAMM_keep.Priority]\nA = 1\n\n[Profiles.SAMM_gone.Priority]\nB = 2\n",
        )
        .expect("write fixture");

        let result = prune_stale_managed_profiles(&root).expect("prune");
        let rendered = result.rendered.expect("changed");
        assert!(rendered.contains("Profiles.SAMM_keep.Priority"));
        assert!(!rendered.contains("SAMM_gone.Priority"));
        assert!(rendered.contains("Profile = Default"));
        assert!(result.reset_active_profile);
        assert_eq!(result.removed_profiles, vec!["SAMM_gone".to_string()]);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
