//! Applying an external ordered list to a profile: its order, activation markers and MO2 separators.

use crate::prelude::{
    AppError, ErrorContext, MAX_CONTROL_FILE_BYTES, Path, ProfileJson, ProfileModEntry,
    Separator, load_profile_for_edit, read_capped, read_profile_json, safe_name,
    set_profile_mod_order_list, state_directory, write_profile_json,
};
use super::super::load_order::{match_mods, matchable_mods, normalize_match_text};
use super::{ExternalOrderFormat, ImportListEntry, parse_import_entries};

pub(crate) struct ImportedOrder
{
    pub(crate) matched: Vec<String>,
    pub(crate) unmatched: Vec<String>,
    /// Mods the list switched on and off, when activation was applied.
    pub(crate) activated: usize,
    pub(crate) deactivated: usize,
}

pub(crate) struct ImportOrderOptions
{
    pub(crate) format: ExternalOrderFormat,
    /// Apply the list's activation markers to matching profile entries, so a
    /// switch from another manager carries which mods are enabled.
    pub(crate) apply_activation: bool,
    /// Report what the list would do without writing the profile, order or
    /// separators: inspect a foreign manager's list before adopting it.
    pub(crate) dry_run: bool,
}

/// Apply an external ordered list (MO2 `modlist.txt`, a Bethesda `plugins.txt`
/// export or a plain list) to the profile. Listed mods come first in file order
/// (reversed for MO2's top-is-highest convention); disabled listed mods keep
/// their slots too. Unlisted enabled mods keep their current relative order
/// after them. Unmatched names are reported. An MO2 list's `_separator` rows
/// are stored as profile separators anchored above the mod listed above them.
pub(crate) fn import_profile_order(
    game_root: &Path,
    profile_name: &str,
    path: &Path,
    options: ImportOrderOptions,
) -> Result<ImportedOrder, AppError>
{
pub(crate)     use super::super::separators::replace_separators;
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read import list {}", path.display()))?;
    let entries = parse_import_entries(&text, options.format);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&profile_path)?;
    let (activated, deactivated) = if options.apply_activation
                                   {
        apply_import_activation(game_root, &mut profile, &entries)?
                                   }
    else
                                   {
        (0, 0)
                                   };
    if activated.saturating_add(deactivated) > 0 && !options.dry_run
    {
        write_profile_json(game_root, &profile)?;
    }
    let mut enabled: Vec<&ProfileModEntry> =
        profile.mods.iter().filter(|entry| entry.enabled).collect();
    enabled.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let all_entries: Vec<&ProfileModEntry> = profile.mods.iter().collect();
    let matchable = matchable_mods(game_root, &all_entries);
    let mut matched = Vec::new();
    let mut unmatched = Vec::new();
    // Each separator remembers the mod listed above it in the source file;
    // its profile position is that mod's slot in the final ascending order.
    let mut separator_anchors: Vec<(String, Option<String>)> = Vec::new();
    let mut above: Option<String> = None;
    // A mod some entry names exactly is that entry's: a looser name that only
    // contains it (`SkyGfx` against `skygfx_hd`) must not take its slot.
    let names_exactly = |name: &str, id: &str| normalize_match_text(name) == normalize_match_text(id);
    let exactly_named: std::collections::BTreeSet<String> = matchable
        .iter()
        .filter(|candidate| {
            return entries
                .iter()
                .any(|entry| !entry.separator && names_exactly(&entry.name, &candidate.id));
        })
        .map(|candidate| candidate.id.clone())
        .collect();
    for entry in &entries
    {
        if entry.separator
        {
            separator_anchors.push((entry.name.clone(), above.clone()));
            continue;
        }
        let candidates: Vec<String> = match_mods(&matchable, &entry.name)
            .into_iter()
            .filter(|id| names_exactly(&entry.name, id) || !exactly_named.contains(id))
            .collect();
        // Several candidates means a substring match the name does not settle;
        // giving the position to whichever mod is listed first would reorder
        // the wrong mod, so the entry is reported instead.
        if candidates.len() > 1
        {
            unmatched.push(format!(
                "{} (ambiguous: {})",
                entry.name,
                candidates.join(", ")
            ));
            continue;
        }
        let Some(id) = candidates.first().cloned() else {
            unmatched.push(entry.name.clone());
            continue;
        };
        above = Some(id.clone());
        if !matched.contains(&id)
        {
            matched.push(id);
        }
    }
    if options.format == ExternalOrderFormat::Mo2
    {
        matched.reverse();
    }
    let mut order = matched.clone();
    for entry in &enabled
    {
        if !order.contains(&entry.id)
        {
            order.push(entry.id.clone());
        }
    }
    if options.dry_run
    {
        return Ok(ImportedOrder {
            matched,
            unmatched,
            activated,
            deactivated,
        });
    }
    set_profile_mod_order_list(game_root, profile_name, &order)?;
    if options.format == ExternalOrderFormat::Mo2 && !separator_anchors.is_empty()
    {
        // A separator's position is a slot in the list the profile shows:
        // every mod, disabled ones included, in load order. The reorder above
        // kept the unlisted mods in their slots, so count against that list.
        let mut shown: Vec<String> = {
            let mut mods = load_profile_for_edit(game_root, profile_name)?.mods;
            mods.sort_by(|left, right| {
                left.load_order
                    .cmp(&right.load_order)
                    .then_with(|| left.id.cmp(&right.id))
            });
            mods.into_iter().map(|entry| entry.id).collect()
        };
        shown.dedup();
        let mut separators = Vec::new();
        for (index, (name, anchor)) in separator_anchors.into_iter().enumerate()
        {
            let position = anchor
                .as_deref()
                .and_then(|id| shown.iter().position(|candidate| candidate == id))
                .unwrap_or(shown.len());
            separators.push(Separator {
                id: format!("separator-{index}-{}", safe_name(&name)),
                name,
                position,
            });
        }
        replace_separators(&state_directory(game_root), profile_name, &separators)?;
    }
    return Ok(ImportedOrder {
        matched,
        unmatched,
        activated,
        deactivated,
    });
}

/// Apply MO2's/Bethesda's activation markers to matching profile entries.
fn apply_import_activation(
    game_root: &Path,
    profile: &mut ProfileJson,
    entries: &[ImportListEntry],
) -> Result<(usize, usize), AppError>
{
    let references: Vec<&ProfileModEntry> = profile.mods.iter().collect();
    let matchable = matchable_mods(game_root, &references);
    let mut activated = 0usize;
    let mut deactivated = 0usize;
    for entry in entries
    {
        if entry.separator
        {
            continue;
        }
        let Some(marker) = entry.enabled else {
            continue;
        };
        for id in match_mods(&matchable, &entry.name)
        {
            let Some(target) = profile
                .mods
                .iter_mut()
                .find(|candidate| candidate.id == id)
            else {
                continue;
            };
            if target.enabled == marker
            {
                continue;
            }
            target.enabled = marker;
            if marker
            {
                activated = activated.saturating_add(1);
            }
            else
            {
                deactivated = deactivated.saturating_add(1);
            }
        }
    }
    return Ok((activated, deactivated));
}
