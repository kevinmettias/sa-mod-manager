//! The CLEO viewer's model: plugins, scripts paired with their companion files, and loose files.

use super::{ContentEntry, BTreeMap, BTreeSet, has_cleo_script_extension};

/// A CLEO script (.cs/.cs4/.cleo …) paired with the companion files that ship
/// alongside it (its `.ini`, `.fxt`, data files sharing the same name), so the
/// viewer can present a script as the unit a modder actually installs.
pub(crate) struct CleoScript<'a>
{
    pub(crate) script: &'a ContentEntry,
    pub(crate) companions: Vec<&'a ContentEntry>,
}

/// The CLEO viewer's model: plugin modules (`.cleo`), scripts with their
/// companions, plus loose files in the CLEO folder that belong to no script.
pub(crate) struct CleoView<'a>
{
    pub(crate) plugins: Vec<&'a ContentEntry>,
    pub(crate) scripts: Vec<CleoScript<'a>>,
    pub(crate) loose: Vec<&'a ContentEntry>,
}

/// Split CLEO-category entries into plugins, scripts-with-companions and loose
/// files. A companion is a non-script file sharing a script's directory and base
/// name (e.g. `cleo/speedo.cs` owns `cleo/speedo.ini`). Plugin modules (`.cleo`,
/// which CLEO5 loads from `cleo_plugins/`) are their own unit, not script
/// companions.
pub(crate) fn cleo_view<'a>(entries: &[&'a ContentEntry]) -> CleoView<'a>
{
    let mut plugins: Vec<&ContentEntry> = Vec::new();
    let mut scripts: Vec<&ContentEntry> = Vec::new();
    let mut companions_by_key: BTreeMap<(String, String), Vec<&'a ContentEntry>> = BTreeMap::new();
    for &entry in entries
    {
        if is_cleo_plugin(&entry.target)
        {
            plugins.push(entry);
        }
        else if is_cleo_script(&entry.target)
        {
            scripts.push(entry);
        }
        else
        {
            let key = directory_and_stem(&entry.target);
            companions_by_key
                .entry((key.dir.to_string(), key.stem.to_string()))
                .or_default()
                .push(entry);
        }
    }
    plugins.sort_by(|left, right| left.target.cmp(&right.target));
    scripts.sort_by(|left, right| left.target.cmp(&right.target));

    let script_keys: BTreeSet<(String, String)> = scripts
        .iter()
        .map(|script| {
            let key = directory_and_stem(&script.target);
            (key.dir.to_string(), key.stem.to_string())
        })
        .collect();

    let script_rows = scripts
        .iter()
        .map(|&script| {
            let key = directory_and_stem(&script.target);
            let mut companions = companions_by_key
                .get(&(key.dir.to_string(), key.stem.to_string()))
                .cloned()
                .unwrap_or_default();
            companions.sort_by(|left, right| left.target.cmp(&right.target));
            CleoScript { script, companions }
        })
        .collect();
    let loose = companions_by_key
        .iter()
        .filter(|(key, _)| !script_keys.contains(*key))
        .flat_map(|(_, files)| files.iter().copied())
        .collect();
    return CleoView {
        plugins,
        scripts: script_rows,
        loose,
    };
}

/// A CLEO5 plugin module (`.cleo`), loaded from `cleo/cleo_plugins/`.
pub(super) fn is_cleo_plugin(target: &str) -> bool
{
    return target.to_ascii_lowercase().ends_with(".cleo");
}

/// A CLEO script: `.cs` (CLEO5), `.cs4` (CLEO4 compat), `.cs3` (CLEO3 compat).
/// Uses the shared extension list so this never drifts from detection.
pub(super) fn is_cleo_script(target: &str) -> bool
{
    return has_cleo_script_extension(&target.to_ascii_lowercase());
}

/// A target's directory and file stem (name without its final extension), used
/// to pair CLEO companions with their script.
pub(super) struct CleoTargetKey<'a>
{
    pub(super) dir: &'a str,
    pub(super) stem: &'a str,
}

pub(super) fn directory_and_stem(target: &str) -> CleoTargetKey<'_>
{
    let (dir, name) = match target.rfind('/') {
        Some(index) => (&target[..index], &target[index + 1..]),
        None => ("", target),
    };
    let stem = match name.rfind('.') {
        Some(index) => &name[..index],
        None => name,
    };
    return CleoTargetKey { dir, stem };
}
