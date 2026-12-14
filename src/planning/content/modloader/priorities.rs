//! `ModLoader`'s per-folder priorities as a profile and the profiles it inherits from apply them.

use super::{BTreeMap, Path, modloader_managed_profile_name, ini_sections, modloader_active_profile, IniSection, read_modloader_ini};

pub(in crate::planning::content) const MODLOADER_BUILTIN_DEFAULT_PRIORITY: i32 = 50;

/// ModLoader's own per-folder load-order priorities, read from
/// `modloader/modloader.ini`. ModLoader loads folders in ascending priority so
/// higher-priority mods apply last and win — a system layered on top of this
/// manager's profile order, worth surfacing so the two are not confused.
#[derive(Clone, Default)]
pub(crate) struct ModLoaderPriorities
{
    pub(crate) default: i32,
    /// Lowercased folder name → priority.
    pub(crate) by_folder: BTreeMap<String, i32>,
}

impl ModLoaderPriorities
{
    /// The effective priority for a modloader mod folder, falling back to the
    /// configured default when the folder has no explicit entry.
    pub(crate) fn for_folder(&self, folder: &str) -> i32
    {
        return self.by_folder
            .get(&folder.to_ascii_lowercase())
            .copied()
            .unwrap_or(self.default);
    }
}

/// Read and parse `<game_root>/modloader/modloader.ini`, if present, as the
/// game applies it when launched normally: for the active ModLoader profile.
pub(crate) fn read_modloader_priorities(game_root: &Path) -> Option<ModLoaderPriorities>
{
    let text = read_modloader_ini(game_root)?;
    return Some(parse_modloader_priorities(&text));
}

/// The priorities a manager profile's runs see: those of its managed ModLoader
/// profile (`SAMM_<profile>`, activated with `-modprof`) once a run wrote one,
/// otherwise those of the active ModLoader profile.
pub(crate) fn read_modloader_priorities_for_profile(
    game_root: &Path,
    profile_name: &str,
) -> Option<ModLoaderPriorities>
{
    let text = read_modloader_ini(game_root)?;
    let managed = modloader_managed_profile_name(profile_name);
    let prefix = format!("profiles.{}.", managed.to_ascii_lowercase());
    let written = ini_sections(&text)
        .iter()
        .any(|section| section.name.to_ascii_lowercase().starts_with(&prefix));
    let profile = if written { managed } else { modloader_active_profile(&text) };
    return Some(parse_modloader_priorities_for(&text, &profile));
}

/// Parse ModLoader's priority config for the active profile (`[Folder.Config]
/// Profile`, `Default` when unset). See [`parse_modloader_priorities_for`].
pub(crate) fn parse_modloader_priorities(text: &str) -> ModLoaderPriorities
{
    return parse_modloader_priorities_for(text, &modloader_active_profile(text));
}

/// Parse ModLoader's priority config as it applies to `profile`. Every
/// ModLoader profile carries its own `[Profiles.<name>.Priority]`, and other
/// profiles' sections apply nowhere. The profile's own section overrides those
/// of the profiles its `Parents` names (nearest first), which override any
/// priority section outside a profile (older layouts such as
/// `[Config.Priority]`). A `DefaultPriority` key (anywhere) or a `default` key
/// in an applying priority section sets the fallback (ModLoader's built-in
/// default is 50).
pub(crate) fn parse_modloader_priorities_for(text: &str, profile: &str) -> ModLoaderPriorities
{
    let mut priorities = ModLoaderPriorities {
        default: MODLOADER_BUILTIN_DEFAULT_PRIORITY,
        by_folder: BTreeMap::new(),
    };
    let sections = ini_sections(text);
    for section in &sections
    {
        for (key, value) in &section.entries
        {
            if key.eq_ignore_ascii_case("defaultpriority")
                && let Ok(number) = value.parse::<i32>()
            {
                priorities.default = number;
            }
        }
    }
    for section in &sections
    {
        let name = section.name.to_ascii_lowercase();
        if name.contains("priority") && !name.starts_with("profiles.")
        {
            apply_priority_section(section, &mut priorities);
        }
    }
    for name in modloader_profile_chain(&sections, profile).iter().rev()
    {
        let wanted = format!("Profiles.{name}.Priority");
        for section in sections
            .iter()
            .filter(|section| section.name.eq_ignore_ascii_case(&wanted))
        {
            apply_priority_section(section, &mut priorities);
        }
    }
    return priorities;
}

pub(in crate::planning::content) fn apply_priority_section(section: &IniSection, priorities: &mut ModLoaderPriorities)
{
    for (key, value) in &section.entries
    {
        if !key.eq_ignore_ascii_case("defaultpriority")
        {
            apply_modloader_priority_value(ModLoaderPriorityEntry { key, value }, priorities);
        }
    }
}

pub(in crate::planning::content) fn apply_modloader_priority_value(entry: ModLoaderPriorityEntry<'_>, priorities: &mut ModLoaderPriorities)
{
    let key = entry.key;
    let value = entry.value;
    let Ok(number) = value.parse::<i32>() else {
        return;
    };
    if key.eq_ignore_ascii_case("default")
    {
        priorities.default = number;
    }
    else
    {
        priorities
            .by_folder
            .insert(key.to_ascii_lowercase(), number);
    }
}

/// `profile` followed by the profiles it inherits through `Parents` in its
/// `[Profiles.<name>.Config]`, nearest first. `$None` and other `$` values
/// name no profile; a cycle stops at the first repeat.
pub(in crate::planning::content) fn modloader_profile_chain(sections: &[IniSection], profile: &str) -> Vec<String>
{
    let mut chain: Vec<String> = Vec::new();
    let mut pending = vec![profile.trim().to_string()];
    while let Some(name) = pending.pop()
    {
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if name.is_empty()
            || name.starts_with('$')
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            || chain.iter().any(|seen| seen.eq_ignore_ascii_case(&name))
        {
            continue;
        }
        let config = format!("Profiles.{name}.Config");
        let parents: Vec<String> = sections
            .iter()
            .filter(|section| section.name.eq_ignore_ascii_case(&config))
            .flat_map(|section| section.entries.iter())
            .filter(|(key, _)| key.eq_ignore_ascii_case("parents"))
            .flat_map(|(_, value)| value.split(','))
            .map(|parent| parent.trim().to_string())
            .collect();
        chain.push(name);
        // Depth-first, earlier parents nearer: push them last so they pop first.
        pending.extend(parents.into_iter().rev());
    }
    return chain;
}

pub(in crate::planning::content) struct ModLoaderPriorityEntry<'a>
{
    pub(in crate::planning::content) key: &'a str,
    pub(in crate::planning::content) value: &'a str,
}
