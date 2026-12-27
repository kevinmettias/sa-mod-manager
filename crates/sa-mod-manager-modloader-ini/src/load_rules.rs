//! Whether ModLoader loads a mod folder, decided from `modloader.ini` the way
//! ModLoader's own profile code decides it.

/// Which profile's rules are wanted, and for which folders.
pub struct LoadRulesQuery<'a>
{
    pub ini: &'a str,
    pub profile: &'a str,
    /// The profile is the parent of the one that will run, and that one gives
    /// each folder a priority of its own: only the lists are inherited.
    pub as_parent: bool,
    pub folders: &'a [String],
}

/// What ModLoader does with the folders of a query. `ExclusiveMods` is not
/// modelled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadRules
{
    /// Only folders an include names load: `ExcludeAllMods`, set by the profile
    /// or inherited from any profile above it.
    pub excluding: bool,
    /// The folders ModLoader skips, spelled as they were asked about.
    pub skipped: Vec<String>,
    /// The ignore entries, as written, that name one of the skipped folders.
    pub ignoring_entries: Vec<String>,
    /// The files the profile ignores in every folder.
    pub ignore_files: Vec<String>,
}

/// The setting under which only included folders load.
pub const EXCLUSION_SETTING: &str = "ExcludeAllMods";

/// The section that lists the folders `profile` includes.
pub fn include_section(profile: &str) -> String
{
    return format!("Profiles.{profile}.IncludeMods");
}

/// The section that lists the folders `profile` ignores.
pub fn ignore_section(profile: &str) -> String
{
    return format!("Profiles.{profile}.IgnoreMods");
}

/// Apply the rules of a profile to folders. A folder loads unless an ignore
/// names it or its priority is 0; under [`EXCLUSION_SETTING`] it loads only when
/// an include names it. ModLoader adds a direct parent's lists to its child's,
/// not a grandparent's.
pub fn load_rules(query: &LoadRulesQuery<'_>) -> LoadRules
{
    let ini = query.ini;
    let mut sources = vec![query.profile.to_string()];
    if !query.as_parent
    {
        sources.extend(profile_parents(ini, query.profile));
    }
    let mut ignored = Vec::new();
    let mut included = Vec::new();
    let mut priorities = Vec::new();
    for source in &sources
    {
        ignored.extend(section_names(ini, source, "IgnoreMods"));
        included.extend(section_names(ini, source, "IncludeMods"));
        if !query.as_parent
        {
            priorities.extend(section_priorities(ini, source));
        }
    }
    let excluding = is_profile_excluding(ini, query.profile, 0);
    let is_skipped = |folder: &str| {
        if excluding
        {
            return !included.iter().any(|pattern| return is_named(pattern, folder));
        }
        // The first entry naming the folder counts, the profile's own before a
        // parent's. ModLoader clamps a negative priority to 0.
        let zeroed = priorities
            .iter()
            .find(|(name, _priority)| return name.eq_ignore_ascii_case(folder))
            .is_some_and(|(_name, priority)| return *priority <= 0);
        return zeroed || ignored.iter().any(|pattern| return is_named(pattern, folder));
    };
    let skipped: Vec<String> =
        query.folders.iter().filter(|folder| return is_skipped(folder)).cloned().collect();
    let ignoring_entries = ignored
        .iter()
        .filter(|pattern| return skipped.iter().any(|folder| return is_named(pattern, folder)))
        .cloned()
        .collect();
    return LoadRules {
        excluding,
        skipped,
        ignoring_entries,
        ignore_files: section_names(ini, query.profile, "IgnoreFiles"),
    };
}

/// The names in one list section of `profile`.
fn section_names(ini: &str, profile: &str, section: &str) -> Vec<String>
{
    return profile_section(ini, profile, section).into_iter().map(|(name, _value)| return name).collect();
}

/// The `[Profiles.<profile>.Priority]` entries whose value is a whole number;
/// anything else is left for ModLoader to read.
fn section_priorities(ini: &str, profile: &str) -> Vec<(String, i32)>
{
    return profile_section(ini, profile, "Priority")
        .into_iter()
        .filter_map(|(name, value)| return value.parse::<i32>().ok().map(|priority| return (name, priority)))
        .collect();
}

/// The profiles `profile` names in its `Parents` setting. A special parent
/// (`$current`, `$none`) is not followed.
fn profile_parents(ini: &str, profile: &str) -> Vec<String>
{
    let config = profile_section(ini, profile, "Config");
    let parents = config
        .iter()
        .find(|(key, _value)| return key.eq_ignore_ascii_case("Parents"))
        .map_or("", |(_key, value)| return value.as_str());
    return parents
        .split(',')
        .map(str::trim)
        .filter(|name| return !name.is_empty() && !name.starts_with('$'))
        .map(str::to_string)
        .collect();
}

/// The lines of one `[Profiles.<profile>.<section>]` block as name and value: a
/// list entry is a bare name, a setting `key = value`. ModLoader reads section
/// names without regard to case, and `;` starts a comment anywhere in a line.
fn profile_section(ini: &str, profile: &str, section: &str) -> Vec<(String, String)>
{
    let header = format!("[Profiles.{profile}.{section}]");
    let mut lines = Vec::new();
    let mut inside = false;
    for raw in ini.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']')
        {
            inside = line.eq_ignore_ascii_case(&header);
            continue;
        }
        if !inside || line.is_empty() || line.starts_with('#')
        {
            continue;
        }
        let (name, value) = line.split_once('=').unwrap_or((line, ""));
        lines.push((name.trim().to_string(), value.trim().to_string()));
    }
    return lines;
}

/// Whether `profile` loads only its included folders: its own setting decides,
/// otherwise any profile above it that sets it.
fn is_profile_excluding(ini: &str, profile: &str, depth: usize) -> bool
{
    if depth > MAX_PARENT_DEPTH
    {
        return false;
    }
    let config = profile_section(ini, profile, "Config");
    let own = config.iter().find(|(key, _value)| return key.eq_ignore_ascii_case(EXCLUSION_SETTING));
    if let Some((_key, value)) = own
    {
        return value.eq_ignore_ascii_case("true") || value == "1";
    }
    let next = depth.saturating_add(1);
    return profile_parents(ini, profile).iter().any(|parent| return is_profile_excluding(ini, parent, next));
}

/// How far a chain of profile parents is followed; a longer one is a cycle.
const MAX_PARENT_DEPTH: usize = 16;

/// Whether `pattern` names `folder`: without regard to case, `*` for any run of
/// characters and `?` for one.
fn is_named(pattern: &str, folder: &str) -> bool
{
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let folder: Vec<char> = folder.to_lowercase().chars().collect();
    let mut at = 0;
    let mut read = 0;
    let mut star: Option<(usize, usize)> = None;
    while read < folder.len()
    {
        let wanted = pattern.get(at).copied();
        if wanted == Some('*')
        {
            star = Some((at, read));
            at = at.saturating_add(1);
        }
        else if wanted == Some('?') || wanted.is_some() && wanted == folder.get(read).copied()
        {
            at = at.saturating_add(1);
            read = read.saturating_add(1);
        }
        else if let Some((star_at, taken)) = star
        {
            // Let the last star take one more character and try again.
            star = Some((star_at, taken.saturating_add(1)));
            at = star_at.saturating_add(1);
            read = taken.saturating_add(1);
        }
        else
        {
            return false;
        }
    }
    return pattern.iter().skip(at).all(|rest| return *rest == '*');
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn folders(names: &[&str]) -> Vec<String>
    {
        return names.iter().map(|name| return (*name).to_string()).collect();
    }

    #[test]
    fn a_profile_applies_its_own_and_its_parents_rules_as_modloader_does()
    {
        let ini = "[Profiles.Mine.Config]\nParents = Base\n\n[Profiles.Mine.Priority]\nKept = 60\nNegative = -5\n\n\
                   [Profiles.Base.Config]\nParents = Root\n\n[Profiles.Base.Priority]\nKept = 0\n\n\
                   [Profiles.Base.IgnoreMods]\n; a comment\nskins? ; and another\n\n[Profiles.Root.IgnoreMods]\nFar\n";
        let asked = folders(&["Kept", "Negative", "SKINS1", "Far", "; a comment"]);
        let rules = load_rules(&LoadRulesQuery { ini, profile: "mine", as_parent: false, folders: &asked });

        assert!(!rules.excluding);
        // The profile's own priority comes before its parent's 0, a negative
        // one is clamped to 0, and a grandparent's list does not reach it.
        assert_eq!(rules.skipped, folders(&["Negative", "SKINS1"]));
        assert_eq!(rules.ignoring_entries, folders(&["skins?"]));
    }

    #[test]
    fn an_inherited_exclusion_loads_only_included_folders()
    {
        let ini = "[Profiles.Base.Config]\nExcludeAllMods = true\n\n[Profiles.Mid.Config]\nParents = Base, $current\n\n\
                   [Profiles.Mid.IncludeMods]\nWanted\n\n[Profiles.Own.Config]\nParents = Base\nExcludeAllMods = false\n";
        let asked = folders(&["wanted", "Other"]);
        let child = load_rules(&LoadRulesQuery { ini, profile: "Mid", as_parent: true, folders: &asked });
        assert!(child.excluding, "the exclusion is inherited through Parents");
        assert_eq!(child.skipped, folders(&["Other"]));

        let own = load_rules(&LoadRulesQuery { ini, profile: "Own", as_parent: false, folders: &asked });
        assert!(!own.excluding, "a profile's own setting overrides an inherited one");
        assert!(own.skipped.is_empty());
    }

    #[test]
    fn a_parents_priorities_do_not_reach_a_profile_that_sets_its_own()
    {
        let ini = "[Profiles.Base.Priority]\nOff = 0\n\n[Profiles.Base.IgnoreFiles]\nreadme.txt ; every copy\n*.bak\n";
        let asked = folders(&["Off"]);
        let inherited = load_rules(&LoadRulesQuery { ini, profile: "Base", as_parent: true, folders: &asked });
        assert!(inherited.skipped.is_empty());
        assert_eq!(inherited.ignore_files, folders(&["readme.txt", "*.bak"]));
        let own = load_rules(&LoadRulesQuery { ini, profile: "Base", as_parent: false, folders: &asked });
        assert_eq!(own.skipped, asked);
    }

    #[test]
    fn a_star_stands_for_any_run_and_a_question_mark_for_one_character()
    {
        for (pattern, folder, named) in [
            ("*", "anything", true),
            ("sk*ns", "Skins", true),
            ("sk*ns", "Skeletons", true),
            ("sk*ns", "Skin", false),
            ("a?c", "abc", true),
            ("a?c", "ac", false),
            ("", "a", false),
        ]
        {
            assert_eq!(is_named(pattern, folder), named, "{pattern} on {folder}");
        }
    }
}
