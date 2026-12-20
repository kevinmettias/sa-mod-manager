//! Removing manager-owned `[Profiles.SAMM_*]` sections for profiles that no
//! longer exist, and resetting an active profile that vanished.

use std::collections::BTreeSet;

/// A managed profile folder is named `<prefix>_<profile>`; the prefix is five
/// bytes and the path has a root plus one component.
const MANAGED_PREFIX_BYTES: usize = 5;

/// The sections ModLoader keeps under one `[Profiles.<name>]`.
const PROFILE_SUBSECTIONS: [&str; 6] =
    ["config", "priority", "ignorefiles", "ignoremods", "includemods", "exclusivemods"];

/// The rewritten ModLoader ini text and what pruning removed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StaleManagedProfilePrune
{
    pub rendered: Option<String>,
    pub removed_profiles: Vec<String>,
    pub reset_active_profile: bool,
}

/// Prune stale managed profile sections from `text`. `live_managed_profiles`
/// holds each live profile's lowercased managed name (`samm_<name>`), as a run
/// writes it into the ini.
pub fn prune_stale_managed_profiles_text(
    text: &str,
    live_managed_profiles: &BTreeSet<String>,
) -> StaleManagedProfilePrune
{
    let mut result = StaleManagedProfilePrune::default();
    // A section belongs to a live profile when it is that profile's own
    // `[Profiles.SAMM_<name>]` or one of its subsections. Matching whole
    // managed names keeps the dotted spelling earlier runs wrote
    // (`SAMM_v1.2`, now `SAMM_v1~2`) from passing for a live profile.
    let is_live = |section: &str| {
        let section = section.to_ascii_lowercase();
        return live_managed_profiles
            .iter()
            .any(|managed| section == *managed || section.starts_with(&format!("{managed}.")));
    };
    let mut out: Vec<String> = Vec::new();
    let mut skipping = false;
    let mut removed: BTreeSet<String> = BTreeSet::new();
    for line in text.lines()
    {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']')
        {
            // Every header starts a new section: only a stale managed one is
            // dropped, and dropping ends at the next header.
            match managed_section(trimmed)
            {
                Some(section) if !is_live(section) =>
                {
                    removed.insert(managed_profile_of(section).to_string());
                    skipping = true;
                    continue;
                }
                _ => skipping = false,
            }
        }
        if skipping
        {
            continue;
        }
        if let Some(profile) = managed_active_profile(trimmed)
        {
            if !is_live(&format!("SAMM_{profile}"))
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
        return result;
    }
    result.removed_profiles = removed.into_iter().collect();
    let mut rendered = out.join("\n");
    rendered.push('\n');
    result.rendered = Some(rendered);
    return result;
}

/// What follows `Profiles.` in a managed `[Profiles.SAMM_<name>...]` header:
/// the profile's managed name, then a subsection such as `.Priority`.
fn managed_section(line: &str) -> Option<&str>
{
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let (root, rest) = inner.split_once('.')?;
    if !root.eq_ignore_ascii_case("Profiles")
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || !rest.to_ascii_lowercase().starts_with("samm_")
    {
        return None;
    }
    return Some(rest);
}

/// The managed profile name a section belongs to, for reporting: the header
/// without the ModLoader subsection it ends in. A stale section from before
/// dots became `~` may name a dotted profile (`SAMM_v1.2`), so only a known
/// subsection is removed.
fn managed_profile_of(section: &str) -> &str
{
    return match section.rsplit_once('.')
    {
        Some((profile, subsection))
            if PROFILE_SUBSECTIONS.contains(&subsection.to_ascii_lowercase().as_str()) =>
        {
            profile
        }
        _ => section,
    };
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
