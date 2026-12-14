use crate::prelude::{
    AppError, ErrorContext, MAX_CONTROL_FILE_BYTES, Path, ProfileJson, ProfileModEntry,
    Separator, Serialize, load_profile_for_edit, log_info, read_capped, read_profile_json,
    read_separators, safe_name, set_profile_mod_order_list, state_directory, write_profile_json,
    write_text_atomic,
};
use super::load_order::{match_mods, matchable_mods, normalize_match_text};


/// One entry from a mature tool's ordered list.
pub(crate) struct ImportListEntry
{
    pub(crate) name: String,
    /// `None` when the format carries no activation marker on this line;
    /// `Some` carries the marker (MO2 `+`/`-`, Bethesda `*`).
    pub(crate) enabled: Option<bool>,
    /// True for an MO2 separator row (`Graphics_separator`): an organizer
    /// divider, not a mod name.
    pub(crate) separator: bool,
}

/// Entries from a mature tool's ordered list. MO2 `modlist.txt` follows MO2's
/// own parser: `-` is disabled, `+` and `*` are enabled (the star marks a mod
/// MO2 treats as foreign), an unprefixed line is an enabled mod name, and a
/// name ending in `_separator` is a group divider. Its first line is a `#`
/// comment; a community-shared copy may carry a UTF-8 BOM, which is stripped
/// here because it would otherwise defeat both the comment and marker checks.
/// MO2 writes top = highest priority, so callers reverse the list. A plain
/// list is load order first-to-last.
pub(crate) fn parse_import_entries(
    text: &str,
    format: ExternalOrderFormat,
) -> Vec<ImportListEntry>
{
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut entries = Vec::new();
    for raw in text.lines()
    {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#')
        {
            continue;
        }
        let (name, enabled) = match format
        {
            ExternalOrderFormat::Mo2 => {
                let mut chars = line.chars();
                match chars.next()
                {
                    Some('+') => (chars.as_str().trim(), Some(true)),
                    Some('-') => (chars.as_str().trim(), Some(false)),
                    Some('*') => (chars.as_str().trim(), Some(true)),
                    _ => (line, Some(true)),
                }
            }
            ExternalOrderFormat::Bethesda => {
                // `plugins.txt` marks enabled plugins with `*`; an unprefixed
                // plugin is installed but disabled, not merely unmarked.
                match line.strip_prefix('*')
                {
                    Some(rest) => (rest.trim(), Some(true)),
                    None => (line, Some(false)),
                }
            }
            ExternalOrderFormat::Plain => (line, None),
        };
        let name = name.trim().trim_matches('"').trim();
        if name.is_empty()
        {
            continue;
        }
        let mut separator = false;
        let mut name = name.to_string();
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if format == ExternalOrderFormat::Mo2 && name.to_ascii_lowercase().ends_with("_separator")
        {
            separator = true;
            name.truncate(name.len() - "_separator".len());
            name = name.trim().to_string();
        }
        entries.push(ImportListEntry {
            name,
            enabled,
            separator,
        });
    }
    return entries;
}

pub(crate) struct ImportedOrder
{
    pub(crate) matched: Vec<String>,
    pub(crate) unmatched: Vec<String>,
    /// Mods the list switched on and off, when activation was applied.
    pub(crate) activated: usize,
    pub(crate) deactivated: usize,
}

/// The external ordered-list format. A marker means different things per
/// tool (MO2's `*` marks a foreign mod as enabled; Bethesda's `*` marks an
/// enabled plugin and an unprefixed line is disabled), so the format is
/// explicit rather than inferred from a single boolean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExternalOrderFormat
{
    /// First-to-last names, no activation markers.
    Plain,
    /// Mod Organizer 2 `modlist.txt`: top = highest priority, `+`/`-`/`*`.
    Mo2,
    /// Bethesda `plugins.txt`: `*` enabled, unprefixed disabled.
    Bethesda,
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
pub(crate)     use super::separators::replace_separators;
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
    if activated + deactivated > 0 && !options.dry_run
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
    let mut activated = 0;
    let mut deactivated = 0;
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
                activated += 1;
            }
            else
            {
                deactivated += 1;
            }
        }
    }
    return Ok((activated, deactivated));
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExportOrderReport
{
    pub(crate) profile: String,
    /// `mo2` for a Mod Organizer `modlist.txt`, `plugins` for a Bethesda-style
    /// `plugins.txt` list of enabled entries.
    pub(crate) format: String,
    pub(crate) path: String,
    pub(crate) mods: usize,
    pub(crate) enabled: usize,
    pub(crate) disabled: usize,
}

/// Write the profile's current order in a format another manager reads: MO2's
/// `modlist.txt` (highest priority first, `+`/`-` prefixed) or a Bethesda-style
/// `plugins.txt` list (`*` on enabled plugins, unprefixed for disabled ones, in
/// load order). This is the inverse of [`import_profile_order`], so an order
/// can move through a mature tool and come back unchanged.
pub(crate) fn export_profile_order(
    game_root: &Path,
    profile_name: &str,
    path: &Path,
    format: ExternalOrderFormat,
) -> Result<ExportOrderReport, AppError>
{
    let mo2 = format == ExternalOrderFormat::Mo2;
    let profile = load_profile_for_edit(game_root, profile_name)?;
    // A higher `load_order` loads later and wins; MO2 lists the winner first.
    // A run applies tied mods in id order, so the later id wins the tie: this
    // is the run's order reversed, tie-break included.
    let mut entries: Vec<&ProfileModEntry> = profile.mods.iter().collect();
    entries.sort_by(|left, right| {
        right
            .load_order
            .cmp(&left.load_order)
            .then_with(|| right.id.cmp(&left.id))
    });
    let enabled = entries.iter().filter(|entry| entry.enabled).count();
    let disabled = entries.len() - enabled;
    let mut lines = Vec::new();
    if mo2
    {
        let separators = read_separators(&state_directory(game_root), profile_name);
        // `entries` is highest-priority first; positions index the ascending
        // list the UI renders, so walk it from the other end.
        let mut ascending: Vec<&ProfileModEntry> = entries.clone();
        ascending.reverse();
        // A separator at or past the end renders below every mod in the
        // ascending view, which is the top of an MO2 list.
        for separator in separators
            .iter()
            .filter(|separator| separator.position >= ascending.len())
        {
            lines.push(format!("+{}_separator", separator.name));
        }
        for index in (0..ascending.len()).rev()
        {
            let entry = ascending[index];
            let marker = if entry.enabled
                         {
                '+'
                         }
            else
                         {
                '-'
                         };
            lines.push(format!("{marker}{}", entry.id));
            for separator in separators
                .iter()
                .filter(|separator| separator.position == index)
            {
                lines.push(format!("+{}_separator", separator.name));
            }
        }
    }
    else
    {
        for entry in entries.iter().rev()
        {
            let marker = if entry.enabled
                         {
                "*"
                         }
            else
                         {
                ""
                         };
            lines.push(format!("{marker}{}", entry.id));
        }
    }
    write_text_atomic(path, &lines.join("\r\n"))?;
    log_info!(
        "exported load order of profile `{profile_name}` to {}",
        path.display()
    );
    let format_name = if mo2
                      {
        "mo2"
                      }
    else
                      {
        "plugins"
                      };
    return Ok(ExportOrderReport {
        profile: profile_name.to_string(),
        format: format_name.to_string(),
        path: path.display().to_string(),
        mods: entries.len(),
        enabled,
        disabled,
    });
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::prelude::{
        ProfileJson, ProfileModActivation, ProfileModEntry, ensure_state, load_profile_for_edit,
        unix_now, write_profile_json,
    };
    use std::env;
    use std::fs;

    fn export_entry(id: &str, activation: ProfileModActivation, load_order: i32) -> ProfileModEntry
    {
        return ProfileModEntry {
            id: id.to_string(),
            enabled: activation.is_enabled(),
            load_order,
            config: std::path::PathBuf::from(format!("{id}.json")),
            ..Default::default()
        };
    }

    #[test]
    fn mo2_import_can_apply_activation_markers()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-activation-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "act".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("high", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "-low
+high
").fixture("write list");
        let imported = import_profile_order(
            &root,
            "act",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: true,
                dry_run: false,
            },
        )
        .fixture("import list");
        assert_eq!(imported.deactivated, 1);
        assert_eq!(imported.activated, 0);
        assert_eq!(
            imported.matched,
            vec!["high".to_string(), "low".to_string()],
            "a disabled entry keeps its slot; MO2's top is highest priority"
        );
        let read = load_profile_for_edit(&root, "act").fixture("read profile");
        let low = read
            .mods
            .iter()
            .find(|entry| entry.id == "low")
            .fixture("low is present");
        assert!(!low.enabled, "the - marker disables the matched entry");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_dry_run_import_reports_without_writing_the_profile()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-dry-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "preview".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("high", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "-low
+high
")
        .fixture("write list");
        let imported = import_profile_order(
            &root,
            "preview",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: true,
                dry_run: true,
            },
        )
        .fixture("preview import");
        assert_eq!(imported.matched, vec!["high".to_string(), "low".to_string()]);
        assert_eq!(imported.deactivated, 1);
        let read = load_profile_for_edit(&root, "preview").fixture("read profile");
        let low = read
            .mods
            .iter()
            .find(|entry| entry.id == "low")
            .fixture("low is present");
        assert!(low.enabled, "a dry run does not apply the - marker");
        assert_eq!(low.load_order, 0, "a dry run does not reorder");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

}
