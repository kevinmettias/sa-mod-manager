//! Finding the Special K profile folder that belongs to one game install.

use crate::prelude::Path;
use std::fs;
use super::SteamInstanceNames;

pub(super) fn profile_folder_names(profiles: &Path) -> Vec<String>
{
    let Ok(entries) = fs::read_dir(profiles) else
    {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .collect();
    names.sort();
    return names;
}

pub(super) fn profile_for_instance(instance: &SteamInstanceNames, profiles: &[String]) -> Option<String>
{
    let mut candidates = Vec::new();
    if let Some(name) = &instance.manifest_name
    {
        candidates.push(name.clone());
    }
    if let Some(folder) = &instance.common_folder
    {
        candidates.push(folder.clone());
    }
    return profiles
        .iter()
        .find(|profile| {
            candidates
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(profile))
        })
        .cloned();
}
