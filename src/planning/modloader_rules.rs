//! Whether ModLoader loads a mod folder, decided from `modloader/modloader.ini`
//! the way ModLoader's own profile code decides it.
use std::path::Path;

/// The rules a ModLoader profile applies to its mod folders. A folder loads
/// unless an ignore names it or its priority is 0; under `ExcludeAllMods` it
/// loads only when an include names it. Names match without regard to case,
/// with `*` and `?`. `ExclusiveMods` is not modelled.
#[derive(Clone, Debug, Default)]
pub(crate) struct ModLoaderLoadRules
{
    /// Only included folders load: `ExcludeAllMods`, set by the profile or
    /// inherited from any profile above it.
    excluding: bool,
    ignored: Vec<String>,
    included: Vec<String>,
    /// Folder name and priority, the profile's own before a parent's.
    priorities: Vec<(String, i32)>,
}

impl ModLoaderLoadRules
{
    /// The rules of `profile` as the active profile: its own lists and
    /// priorities, then those of each profile its `Parents` names. ModLoader
    /// adds a direct parent's lists to its child's, not a grandparent's.
    pub(crate) fn for_profile(ini: &str, profile: &str) -> Self
    {
        let parents = profile_parents(ini, profile);
        let mut sources = vec![profile.to_string()];
        sources.extend(parents);
        let mut rules = Self {
            excluding: is_profile_excluding(ini, profile, 0),
            ..Self::default()
        };
        for source in &sources
        {
            let ignored = section_names(ini, source, "IgnoreMods");
            let included = section_names(ini, source, "IncludeMods");
            let priorities = section_priorities(ini, source);
            rules.ignored.extend(ignored);
            rules.included.extend(included);
            rules.priorities.extend(priorities);
        }
        return rules;
    }

    /// The rules a profile inheriting `parent` applies to a folder it gives a
    /// priority of its own, as the manager's run profile does every folder it
    /// enables: `parent`'s lists, and `ExcludeAllMods` as `parent` resolves it.
    pub(crate) fn for_child_of(ini: &str, parent: &str) -> Self
    {
        return Self {
            excluding: is_profile_excluding(ini, parent, 0),
            ignored: section_names(ini, parent, "IgnoreMods"),
            included: section_names(ini, parent, "IncludeMods"),
            priorities: Vec::new(),
        };
    }

    /// Whether only the folders an include names load.
    pub(crate) fn is_excluding(&self) -> bool
    {
        return self.excluding;
    }

    /// Whether ModLoader skips `folder` under these rules.
    pub(crate) fn skips(&self, folder: &str) -> bool
    {
        if self.excluding
        {
            return !is_named(&self.included, folder);
        }
        let zeroed = self.priority(folder).is_some_and(|priority| priority <= 0);
        return zeroed || is_named(&self.ignored, folder);
    }

    /// The folder's priority: the first entry naming it, the profile's own
    /// before a parent's. ModLoader clamps a negative one to 0.
    fn priority(&self, folder: &str) -> Option<i32>
    {
        return self
            .priorities
            .iter()
            .find(|(name, _priority)| name.eq_ignore_ascii_case(folder))
            .map(|(_name, priority)| *priority);
    }

    /// The ignore entries, as written, that name any of `folders`.
    pub(crate) fn ignores_naming(&self, folders: &[String]) -> Vec<&str>
    {
        return self
            .ignored
            .iter()
            .filter(|pattern| folders.iter().any(|folder| is_named(std::slice::from_ref(*pattern), folder)))
            .map(String::as_str)
            .collect();
    }

}

/// The names in one list section of `profile`.
fn section_names(ini: &str, profile: &str, section: &str) -> Vec<String>
{
    return profile_section(ini, profile, section)
        .into_iter()
        .map(|(name, _value)| name)
        .collect();
}

/// The `[Profiles.<profile>.Priority]` entries whose value is a whole number;
/// anything else is left for ModLoader to read.
fn section_priorities(ini: &str, profile: &str) -> Vec<(String, i32)>
{
    return profile_section(ini, profile, "Priority")
        .into_iter()
        .filter_map(|(name, value)| value.parse::<i32>().ok().map(|priority| (name, priority)))
        .collect();
}

/// Whether any of `patterns` names `folder`, as ModLoader matches mod names.
fn is_named(patterns: &[String], folder: &str) -> bool
{
    return super::should_skip_file(patterns, Path::new(folder));
}

/// The profiles `profile` names in its `Parents` setting. A special parent
/// (`$current`, `$none`) is not followed.
fn profile_parents(ini: &str, profile: &str) -> Vec<String>
{
    let config = profile_section(ini, profile, "Config");
    let parents = config
        .iter()
        .find(|(key, _value)| key.eq_ignore_ascii_case("Parents"))
        .map_or("", |(_key, value)| value.as_str());
    return parents
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.starts_with('$'))
        .map(str::to_string)
        .collect();
}

/// The lines of one `[Profiles.<profile>.<section>]` block as name and value:
/// a list entry is a bare name, a setting `key = value`. ModLoader reads
/// section names without regard to case.
fn profile_section(ini: &str, profile: &str, section: &str) -> Vec<(String, String)>
{
    let header = format!("[Profiles.{profile}.{section}]");
    let mut lines = Vec::new();
    let mut inside = false;
    for raw in ini.lines()
    {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']')
        {
            inside = line.eq_ignore_ascii_case(&header);
            continue;
        }
        if !inside || !is_ini_entry(line)
        {
            continue;
        }
        let (name, value) = line.split_once('=').unwrap_or((line, ""));
        lines.push((name.trim().to_string(), value.trim().to_string()));
    }
    return lines;
}

/// Whether a trimmed ini line holds a setting or a list entry: not blank, and
/// not a comment (`;` or `#` first).
fn is_ini_entry(line: &str) -> bool
{
    return !line.is_empty() && !line.starts_with([';', '#']);
}

/// Whether `profile` loads only its included folders: its own
/// `ExcludeAllMods` decides, otherwise any profile above it that sets it.
fn is_profile_excluding(ini: &str, profile: &str, depth: usize) -> bool
{
    if depth > MAX_PARENT_DEPTH
    {
        return false;
    }
    let config = profile_section(ini, profile, "Config");
    let own = config.iter().find(|(key, _value)| key.eq_ignore_ascii_case("ExcludeAllMods"));
    if let Some((_key, value)) = own
    {
        return value.eq_ignore_ascii_case("true") || value == "1";
    }
    let next = depth.saturating_add(1);
    return profile_parents(ini, profile)
        .iter()
        .any(|parent| is_profile_excluding(ini, parent, next));
}

/// How far a chain of profile parents is followed; a longer one is a cycle.
const MAX_PARENT_DEPTH: usize = 16;

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_profile_applies_its_own_and_its_parents_rules_as_modloader_does()
    {
        let ini = "[Profiles.Mine.Config]\nParents = Base\n\n[Profiles.Mine.Priority]\nKept = 60\nNegative = -5\n\n\
                   [Profiles.Base.Config]\nParents = Root\n\n[Profiles.Base.Priority]\nKept = 0\n\n\
                   [Profiles.Base.IgnoreMods]\n; a comment\nskins?\n\n[Profiles.Root.IgnoreMods]\nFar\n";
        let rules = ModLoaderLoadRules::for_profile(ini, "mine");

        assert!(!rules.skips("Kept"), "the profile's own priority comes before its parent's 0");
        assert!(rules.skips("Negative"), "a negative priority is clamped to 0");
        assert!(rules.skips("SKINS1"), "a parent's ignore applies, without regard to case");
        assert!(!rules.skips("Far"), "a grandparent's list does not reach the profile");
        assert!(!rules.skips("; a comment"), "a comment names nothing");
        assert_eq!(rules.ignores_naming(&["skins2".to_string()]), vec!["skins?"]);
    }

    #[test]
    fn an_inherited_exclusion_loads_only_included_folders()
    {
        let ini = "[Profiles.Base.Config]\nExcludeAllMods = true\n\n[Profiles.Mid.Config]\nParents = Base, $current\n\n\
                   [Profiles.Mid.IncludeMods]\nWanted\n\n[Profiles.Own.Config]\nParents = Base\nExcludeAllMods = false\n";

        let child = ModLoaderLoadRules::for_child_of(ini, "Mid");
        assert!(child.is_excluding(), "the exclusion is inherited through Parents");
        assert!(!child.skips("wanted"));
        assert!(child.skips("Other"));
        let own = ModLoaderLoadRules::for_profile(ini, "Own");
        assert!(!own.is_excluding(), "a profile's own setting overrides an inherited one");
    }
}
