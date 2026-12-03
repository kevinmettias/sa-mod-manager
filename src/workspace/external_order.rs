use crate::prelude::{
    AppError, ErrorContext, MAX_CONTROL_FILE_BYTES, Path, ProfileJson, ProfileModEntry,
    Serialize, load_profile_for_edit, log_info, read_capped,
    read_profile_json, set_profile_mod_order_list, state_directory, write_profile_json,
    write_text_atomic,
};
use super::load_order::{match_mods, matchable_mods};

/// One entry from a mature tool's ordered list.
pub(crate) struct ImportListEntry
{
    pub(crate) name: String,
    /// `None` when the format carries no activation marker on this line;
    /// `Some` carries the marker (MO2 `+`/`-`, Bethesda `*`).
    pub(crate) enabled: Option<bool>,
}

/// Entries from a mature tool's ordered list. MO2 `modlist.txt` follows MO2's
/// own parser: `-` is disabled, `+` and `*` are enabled (the star marks a mod
/// MO2 treats as foreign), an unprefixed line is an enabled mod name, and
/// separators are ordinary entries with no special syntax. Its first line is a
/// `#` comment; a community-shared copy may carry a UTF-8 BOM, which is
/// stripped here because it would otherwise defeat both the comment and marker
/// checks. MO2 writes top = highest priority, so callers reverse the list. A
/// plain list is load order first-to-last.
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
        if !name.is_empty()
        {
            entries.push(ImportListEntry {
                name: name.to_string(),
                enabled,
            });
        }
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
}

/// Apply an external ordered list (MO2 `modlist.txt`, a LOOT-style export or a
/// plain list) to the profile. Listed enabled mods come first in file order
/// (reversed for MO2's top-is-highest convention); unlisted enabled mods keep
/// their current relative order after them. Unmatched names are reported.
pub(crate) fn import_profile_order(
    game_root: &Path,
    profile_name: &str,
    path: &Path,
    options: ImportOrderOptions,
) -> Result<ImportedOrder, AppError>
{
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
    if activated + deactivated > 0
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
    let matchable = matchable_mods(game_root, &enabled);
    let mut matched = Vec::new();
    let mut unmatched = Vec::new();
    for entry in entries.iter().filter(|entry| entry.enabled != Some(false))
    {
        let candidates = match_mods(&matchable, &entry.name);
        let Some(id) = candidates.first().cloned() else {
            unmatched.push(entry.name.clone());
            continue;
        };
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
    set_profile_mod_order_list(game_root, profile_name, &order)?;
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
    mo2: bool,
) -> Result<ExportOrderReport, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    // A higher `load_order` loads later and wins; MO2 lists the winner first.
    let mut entries: Vec<&ProfileModEntry> = profile.mods.iter().collect();
    entries.sort_by(|left, right| {
        right
            .load_order
            .cmp(&left.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let enabled = entries.iter().filter(|entry| entry.enabled).count();
    let disabled = entries.len() - enabled;
    let mut lines = Vec::new();
    if mo2
    {
        for entry in &entries
        {
            let marker = if entry.enabled { '+' } else { '-' };
            lines.push(format!("{marker}{}", entry.id));
        }
    }
    else
    {
        for entry in entries.iter().rev()
        {
            let marker = if entry.enabled { "*" } else { "" };
            lines.push(format!("{marker}{}", entry.id));
        }
    }
    write_text_atomic(path, &lines.join("\r\n"))?;
    log_info!(
        "exported load order of profile `{profile_name}` to {}",
        path.display()
    );
    let format_name = if mo2 { "mo2" } else { "plugins" };
    return Ok(ExportOrderReport {
        profile: profile_name.to_string(),
        format: format_name.to_string(),
        path: path.display().to_string(),
        mods: entries.len(),
        enabled,
        disabled,
    });
}

/// The format an `--import-list` selects. Naming it here keeps the CLI from
/// spelling out the same three-way choice, and makes the marker semantics one
/// explicit decision.
pub(crate) fn import_list_format(mo2: bool, bethesda: bool) -> ExternalOrderFormat
{
    return if mo2
    {
        ExternalOrderFormat::Mo2
    }
    else if bethesda
    {
        ExternalOrderFormat::Bethesda
    }
    else
    {
        ExternalOrderFormat::Plain
    };
}
