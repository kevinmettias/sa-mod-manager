//! Marks option groups: named option folders, variant and edition families, and shared payload alternatives.

use super::{PackageEntry, EntryClassificationState, package_folder_paths, is_documentation_path, is_uninstall_path, detect_option_group, BTreeMap, BTreeSet, variant_family_key, is_parenthesized_name, GameAdapterId, is_conditional_folder_name, InstallCandidate, option_family_root, file_name};

/// Alternate-name matching needs two members; a token pair comparison spans
/// two tokens; a path has at least two parts.
pub(in crate::planning::analysis) const MIN_FOLDERS: usize = 2;

pub(in crate::planning::analysis) const TOKEN_PAIR: usize = 2;

pub(in crate::planning::analysis) const MIN_EFFECTIVE: usize = 2;

/// Option folders named by their own path, including folders implied only by a
/// file's path: a zip need not store directory entries, so name-based option
/// detection must not depend on how the archive was written.
pub(in crate::planning::analysis) fn mark_named_option_folders(entries: &[PackageEntry], state: &mut EntryClassificationState)
{
    for path in package_folder_paths(entries)
    {
        if is_documentation_path(&path) || is_uninstall_path(&path)
        {
            continue;
        }
        if let Some(option) = detect_option_group(&path)
        {
            state.option_roots.insert(option);
        }
    }
}

/// Real packages ship the same payload several ways: resolution folders
/// (`720p`, `1080p +`), texture sizes (`2K` / `4K`) or alternative runtimes
/// (`AsiVersion` / `WrapperVersion`). Installing every sibling copies the same
/// files onto themselves and the last one wins silently. Sibling folders whose
/// names differ only by a variant marker are one choice, so each becomes an
/// option group: skipped unless explicitly included.
pub(in crate::planning::analysis) fn mark_variant_option_groups(entries: &[PackageEntry], state: &mut EntryClassificationState)
{
    // Work from every folder, not only detected candidates: an alternative can
    // consist of files no detector recognises and still be the other half of a
    // choice. Siblings are compared under their shared parent, so a choice
    // nested below a wrapper folder (`Mod/Add-on` beside `Mod/Replace`) is
    // found too.
    let mut families: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for entry in entries
    {
        // Reference trees (old versions, backups, examples) are not choices.
        if is_documentation_path(&entry.path)
        {
            continue;
        }
        let parts: Vec<&str> = entry
            .path
            .split('/')
            .filter(|part| !part.is_empty())
            .collect();
        let folder_count = if entry.is_dir {
            parts.len()
        } else {
            parts.len().saturating_sub(1)
        };
        for index in 0..folder_count
        {
            let Some((&folder, ancestors)) = parts.get(..=index).and_then(<[&str]>::split_last) else {
                break;
            };
            let key = variant_family_key(folder);
            let parent = ancestors.join("/");
            let full = if parent.is_empty()
            {
                folder.to_string()
            }
            else
            {
                format!("{parent}/{folder}")
            };
            // A parenthesized variant ("(low textures)") is an alternative to
            // the payload beside it even when no same-family sibling exists;
            // installing it silently would overwrite the chosen quality.
            if key.is_some() && is_parenthesized_name(folder)
            {
                state.option_roots.insert(full.clone());
                state.context_hints.insert(
                    "a parenthesized variant folder is a selectable option".to_string(),
                );
            }
            let Some(key) = key else {
                continue;
            };
            families
                .entry((parent, key))
                .or_default()
                .insert(full);
        }
    }
    for folders in families.values()
    {
        if folders.len() < MIN_FOLDERS
        {
            continue;
        }
        state.option_roots.extend(folders.iter().cloned());
        state.context_hints.insert(
            "mutually exclusive variant folders detected; include one with --include or the profile option list".to_string(),
        );
    }
}

/// GTA V vehicle packages ship replacement content, add-on content, or both.
/// When only replacement folders exist, say so: the manager installs them as
/// replacements, and add-on delivery needs the author's add-on pack or an
/// OpenIV-built `dlc.rpf` — conversion is not something a copy can do.
pub(in crate::planning::analysis) fn mark_replace_only_delivery_hint(
    entries: &[PackageEntry],
    adapter: Option<GameAdapterId>,
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
    state: &mut EntryClassificationState,
)
{
    let addon_dlc = match compatibility
    {
        Some(compatibility) => compatibility.content.add_on_delivery_support,
        None => adapter
            .map(|adapter| adapter.has_add_on_delivery_support())
            .unwrap_or(false),
    };
    if !addon_dlc
    {
        return;
    }
    let mut families: BTreeMap<String, (bool, bool)> = BTreeMap::new();
    for path in package_folder_paths(entries)
    {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let Some((name, ancestors)) = parts.split_last() else {
            continue;
        };
        let tokens: Vec<String> = name
            .to_ascii_lowercase()
            .split(|character: char| !character.is_ascii_alphanumeric())
            .filter(|token| !token.is_empty())
            .map(str::to_string)
            .collect();
        let is_replace = tokens.iter().any(|token| matches!(token.as_str(), "replace" | "replacement"));
        let is_addon = tokens.iter().any(|token| token == "addon")
            || tokens.windows(TOKEN_PAIR).any(|pair| pair == ["add", "on"]);
        if !is_replace && !is_addon
        {
            continue;
        }
        let parent = ancestors.join("/");
        let family = families.entry(parent).or_default();
        family.0 = family.0 || is_replace;
        family.1 = family.1 || is_addon;
    }
    if families.values().any(|(replace, addon)| *replace && !*addon)
    {
        state.context_hints.insert(
            "replace-only vehicle content: installed as a replacement; add-on delivery needs the author's add-on pack or an OpenIV-built dlc.rpf (not converted automatically)".to_string(),
        );
    }
}

/// Adapter edition folders (`IV/` beside `EFLC/`) are one delivery choice when
/// a package offers them inside an explicit option tree. The choice is the
/// edition folder itself; episode trees inside it (`TLAD/`, `TBoGT/`) stay
/// cumulative parts of that edition, so they are never split into options.
pub(in crate::planning::analysis) fn mark_edition_option_families(
    entries: &[PackageEntry],
    variant_tokens: &[&str],
    state: &mut EntryClassificationState,
)
{
    let mut families: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in package_folder_paths(entries)
    {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let Some((name, ancestors)) = parts.split_last() else {
            continue;
        };
        if !variant_tokens
            .iter()
            .any(|token| token.eq_ignore_ascii_case(name))
        {
            continue;
        }
        // An episode tree inside an edition is cumulative, not a choice.
        if ancestors
            .last()
            .is_some_and(|parent| {
                variant_tokens
                    .iter()
                    .any(|token| token.eq_ignore_ascii_case(parent))
            })
        {
            continue;
        }
        if !ancestors.iter().any(|segment| is_option_like_segment(segment))
        {
            continue;
        }
        families
            .entry(ancestors.join("/"))
            .or_default()
            .insert(path);
    }
    let mut families_found = false;
    for folders in families.values()
    {
        if folders.len() < MIN_FOLDERS
        {
            continue;
        }
        families_found = true;
        state.option_roots.extend(folders.iter().cloned());
    }
    if families_found
    {
        state.context_hints.insert(
            "edition folders (IV/EFLC) are one choice; episode trees inside an edition stay cumulative"
                .to_string(),
        );
    }
}

pub(in crate::planning::analysis) fn is_option_like_segment(segment: &str) -> bool
{
    let lower = segment.to_ascii_lowercase();
    return lower.contains("option") || is_conditional_folder_name(&lower);
}

/// Payload folders with the same file names are complete alternatives: each
/// becomes an option group, skipped until included. A strict-subset sibling is
/// an overlay (a bonus/upscaled copy) unless its name marks an edition or
/// version. Adapter game-variant folders (`IV/`, `EFLC/`, `TBoGT/`) are
/// cumulative parts of one install, never a choice.

pub(in crate::planning::analysis) fn mark_shared_payload_options(
    roots: &BTreeMap<String, InstallCandidate>,
    variant_tokens: &[&str],
    state: &mut EntryClassificationState,
)
{
    let mut owners: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut names_by_source: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for candidate in roots.values()
    {
        let source = option_family_root(candidate.source_root.trim_matches('/'));
        if source == "."
        {
            continue;
        }
        // Episode/variant trees are cumulative parts of one install, so a
        // payload inside one is never the alternative to another. The token
        // can be any path segment (`update/TBoGT/common` beside
        // `update/common`), not only the first.
        let has_variant_segment = source.split('/').any(|segment| {
            variant_tokens
                .iter()
                .any(|token| token.eq_ignore_ascii_case(segment))
        });
        // A conditional add-on is optional on its own; it must not turn the
        // main payload into the "other" alternative.
        let has_conditional_segment = source
            .split('/')
            .any(is_conditional_folder_name);
        if has_variant_segment || has_conditional_segment
        {
            continue;
        }
        let source = source.as_str();
        let source_names = names_by_source.entry(source.to_string()).or_default();
        // The alternative is the whole payload root, which can be nested
        // (`Default/Nipple 1/Bush` beside `Default/Nipple 1/Trimmed`): use the
        // candidate source, not only its first folder.
        for file in &candidate.file_paths
        {
            let Some(name) = file.rsplit('/').next() else {
                continue;
            };
            let name = name.to_ascii_lowercase();
            if name.is_empty()
            {
                continue;
            }
            source_names.insert(name.clone());
            owners.entry(name).or_default().insert(source.to_string());
        }
    }
    let mut alternatives: BTreeSet<String> = BTreeSet::new();
    for tops in owners.values()
    {
        // A candidate whose names are a strict subset of another's is an
        // overlay of the same files (a bonus or upscaled copy), not a different
        // complete choice; dropping it keeps the main payload a root.
        let effective: Vec<&String> = tops
            .iter()
            .filter(|source| !is_overlay_source(source, tops, &names_by_source))
            .collect();
        if effective.len() < MIN_EFFECTIVE
        {
            continue;
        }
        alternatives.extend(effective.into_iter().cloned());
    }
    if alternatives.is_empty()
    {
        return;
    }
    for folder in alternatives
    {
        state.option_roots.insert(folder);
    }
    state.context_hints.insert(
        "folders ship the same file names; treated as alternatives — include one".to_string(),
    );
}

/// Whether a candidate's file names are a strict subset of another candidate's
/// in the same shared-name family: an overlay of the same files rather than a
/// different complete choice.
pub(in crate::planning::analysis) fn is_overlay_source(
    source: &str,
    tops: &BTreeSet<String>,
    names_by_source: &BTreeMap<String, BTreeSet<String>>,
) -> bool
{
    // A reduced edition ships fewer files on purpose: a complete alternative,
    // not an overlay. A subset named Bonus/Patch/Upscaled has no marker.
    let reduced_edition = matches!(
        variant_family_key(&file_name(source).to_ascii_lowercase()).as_deref(),
        Some("kind:edition" | "kind:version" | "kind:variant" | "kind:alternative")
    );
    if reduced_edition
    {
        return false;
    }
    let Some(names) = names_by_source.get(source) else {
        return false;
    };
    return tops.iter().any(|other| {
        if other == source
        {
            return false;
        }
        let Some(other_names) = names_by_source.get(other) else {
            return false;
        };
        names.is_subset(other_names) && names.len() < other_names.len()
    });
}
