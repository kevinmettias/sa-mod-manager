//! What the game's package declares about its loader, as the host sends it.

use sa_mod_manager_plugin_contract::loader;
use serde_json::Value;

/// The values the config file falls back to. They are the package's: this
/// crate knows how the file is written, not what a game's package chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoaderFacts
{
    pub default_priority: i32,
    pub priority_limit: i32,
    /// Empty for a loader without profiles, as is the next one.
    pub default_profile: String,
    pub managed_prefix: String,
}

impl LoaderFacts
{
    /// The facts in the `loader` object of `request`; `None` when it has none,
    /// or one without the numbers every loader has.
    #[must_use]
    pub fn of_request(request: &Value) -> Option<Self>
    {
        let declared = request.get(loader::LOADER)?;
        let number = |name: &str| return declared.get(name)?.as_i64().and_then(|value| return i32::try_from(value).ok());
        let text = |name: &str| return declared.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
        return Some(Self {
            default_priority: number(loader::DEFAULT_PRIORITY)?,
            priority_limit: number(loader::PRIORITY_LIMIT)?,
            default_profile: text(loader::DEFAULT_PROFILE),
            managed_prefix: text(loader::MANAGED_PREFIX),
        });
    }

    /// Whether the manager wrote the profile `name`.
    #[must_use]
    pub fn is_managed(&self, name: &str) -> bool
    {
        return !self.managed_prefix.is_empty()
            && name.to_ascii_lowercase().starts_with(&self.managed_prefix.to_ascii_lowercase());
    }
}

#[cfg(test)]
mod tests
{
    use super::LoaderFacts;
    use crate::{
        modloader_active_profile, modloader_managed_profile_name, modloader_priority_limit,
        parse_modloader_priorities, prune_stale_managed_profiles_text, render_modloader_priority_ini,
    };
    use serde_json::json;
    use std::collections::{BTreeMap, BTreeSet};

    /// A loader no shipped package has, so that a value of Mod Loader's own
    /// would show.
    fn other_loader() -> LoaderFacts
    {
        let request = json!({ "loader": {
            "default_priority": 7, "priority_limit": 20, "default_profile": "Main", "managed_prefix": "Mine-",
        } });
        return LoaderFacts::of_request(&request).expect("the facts of a loader");
    }

    #[test]
    fn a_config_that_names_nothing_falls_back_to_what_the_package_declares()
    {
        let loader = other_loader();
        assert_eq!(modloader_active_profile("", &loader), "Main");
        assert_eq!(modloader_priority_limit("", &loader), 20);
        assert_eq!(parse_modloader_priorities("", &loader).default, 7);
        assert_eq!(modloader_managed_profile_name("v1.2", &loader), "Mine-v1~2");
    }

    #[test]
    fn only_profiles_with_the_declared_prefix_are_pruned_and_the_declared_default_takes_over()
    {
        let text = "[Folder.Config]\nProfile = Mine-gone\n\n[Profiles.Mine-gone.Priority]\na = 1\n[Profiles.SAMM_x.Priority]\nb = 2\n";
        let pruned = prune_stale_managed_profiles_text(text, &BTreeSet::new(), &other_loader());
        assert_eq!(pruned.removed_profiles, ["Mine-gone"]);
        assert!(pruned.reset_active_profile);
        let rendered = pruned.rendered.expect("the file changed");
        assert!(rendered.contains("Profile = Main\n"), "{rendered}");
        assert!(rendered.contains("[Profiles.SAMM_x.Priority]\nb = 2\n"), "{rendered}");
    }

    #[test]
    fn a_request_without_the_numbers_of_the_loader_has_no_facts()
    {
        assert_eq!(LoaderFacts::of_request(&json!({})), None);
        assert_eq!(LoaderFacts::of_request(&json!({ "loader": { "default_priority": 50 } })), None);
        let plain = json!({ "loader": { "default_priority": 50, "priority_limit": 100, "default_profile": null } });
        let plain = LoaderFacts::of_request(&plain).expect("a loader without profiles has facts");
        assert!(!plain.is_managed("anything"), "no prefix claims every profile");
    }

    #[test]
    fn a_rendered_config_keeps_windows_line_ends_and_a_folder_that_is_switched_off()
    {
        let existing = "[Folder.Config]\r\nProfile = Main\r\n\r\n[Profiles.Main.Priority]\r\nold = 5\r\n";
        let priorities = BTreeMap::from([("off".to_string(), 0), ("on".to_string(), 9)]);
        let rendered = render_modloader_priority_ini(Some(existing), "Main", 20, &priorities).expect("two folders are new");
        assert!(rendered.contains("off = 0\r\n") && rendered.contains("on = 9\r\n"), "{rendered:?}");
        assert!(rendered.starts_with(existing.trim_end()), "{rendered:?}");
        assert!(!rendered.replace("\r\n", "").contains('\n'), "{rendered:?}");
    }
}
