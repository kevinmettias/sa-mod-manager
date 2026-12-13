// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Optional human presentation for a profile. Stored in the profile's `extra`
/// map so the profile id/file name, environments, save sets and ModLoader
/// sections keyed by it never change.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProfileDisplay
{
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
}

pub(crate) fn profile_display(profile: &ProfileJson) -> ProfileDisplay
{
    return ProfileDisplay {
        title: extra_string(profile, "display_name"),
        description: extra_string(profile, "description"),
    };
}

fn extra_string(profile: &ProfileJson, key: &str) -> Option<String>
{
    return profile
        .extra
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
}

/// The label to show in pickers and headings: the owner's title, else a readable
/// form of the stable profile id.
pub(crate) fn profile_label(profile: &ProfileJson) -> String
{
    let display = profile_display(profile);
    return display
        .title
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| humanize_mod_name(&profile.name));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn label_prefers_the_owner_title_and_falls_back_to_a_readable_id()
    {
        let plain = ProfileJson {
            name: "save-july-2026".to_string(),
            ..Default::default()
        };
        assert_eq!(profile_label(&plain), "Save July 2026");

        let mut titled = plain;
        titled.extra.insert(
            "display_name".to_string(),
            serde_json::Value::String("July 2026 Save — All Mods".to_string()),
        );
        assert_eq!(profile_label(&titled), "July 2026 Save — All Mods");
        assert_eq!(
            profile_display(&titled).title.as_deref(),
            Some("July 2026 Save — All Mods")
        );
    }
}
