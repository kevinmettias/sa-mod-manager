//! The manager-owned `ModLoader` profile: its name and parent, and its rendered `Config`, `IgnoreMods` and `IgnoreFiles` sections.

use super::{safe_name, render_modloader_priority_ini, BTreeMap, modloader_priority_limit, set_folder_config_value, FolderConfigEdit};

/// The name of the manager-owned ModLoader profile for a given manager profile.
/// Prefixed and sanitized so it never collides with a user's own profiles and is
/// safe inside `[Profiles.<name>.*]` headers and a `-modprof <name>` argument.
/// ModLoader splits such a header on every dot and ignores one that is not
/// exactly three parts, so a dot a profile name keeps (`v1.2`) left the whole
/// managed profile unread. A dot becomes `~`, which `safe_name` never produces,
/// so two manager profiles cannot share one ModLoader profile.
pub(crate) fn modloader_managed_profile_name(profile_name: &str) -> String
{
    return format!("SAMM_{}", safe_name(profile_name).replace('.', "~"));
}

/// The profile a managed ModLoader profile inherits from: the user's own
/// active profile, so their hand-set priorities and ignore lists still apply,
/// but never a managed one. ModLoader adds a parent's IgnoreMods to its
/// child's, so inheriting another manager profile (left active by
/// `--activate` and `cleanup-run --keep-ini`) ignored every mod it disabled.
pub(crate) fn modloader_managed_parent(active: &str) -> String
{
    let managed = active
        .get(..MANAGED_PROFILE_PREFIX.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(MANAGED_PROFILE_PREFIX));
    return if managed { "Default".to_string() } else { active.to_string() };
}

/// The prefix of every manager-owned ModLoader profile name.
pub(in crate::planning::content) const MANAGED_PROFILE_PREFIX: &str = "SAMM_";

pub(crate) fn render_modloader_managed_profile(
    request: ModLoaderManagedProfileRender<'_>,
) -> Option<String>
{
    let base = request.existing.unwrap_or("");
    let config_result = ensure_profile_config_section(ProfileConfigSectionEdit { text: base, profile: request.profile, parent: request.parent });
    let with_config = config_result.text;
    let config_changed = config_result.changed;
    // Layer the priority section on top of the (possibly config-augmented) text.
    // Passing a non-empty text avoids the "fresh file" path, so we never write a
    // `[Folder.Config] Profile =` line — activation is via -modprof only.
    let priority = render_modloader_priority_ini(
        Some(&with_config),
        request.profile,
        request.limit,
        request.folder_priorities,
    );
    let after_priority = priority.clone().unwrap_or(with_config);
    // Regenerate our own IgnoreMods / IgnoreFiles blocks (we fully own this
    // profile's sections): disabled mods, then per-file exclusion globs.
    let mods_result = set_profile_list_section(ProfileListSectionEdit { text: &after_priority, profile: request.profile, section: "IgnoreMods", entries: request.ignore_folders });
    let after_ignore_mods = mods_result.text;
    let mods_changed = mods_result.changed;
    let files_result = set_profile_list_section(ProfileListSectionEdit { text: &after_ignore_mods, profile: request.profile, section: "IgnoreFiles", entries: request.ignore_files });
    let files_changed = files_result.changed;
    let limit_result = raise_priority_limit(&files_result.text, request.limit);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    return if config_changed || priority.is_some() || mods_changed || files_changed || limit_result.changed
    {
        Some(limit_result.text)
    }
    else
    {
        None
    };
}

/// Render a `modloader.ini` that expresses the profile as a native ModLoader
/// profile: a `[Profiles.<profile>.Config]` (inheriting `parent` so the user's
/// own settings still apply), a `[Profiles.<profile>.Priority]` section from load
/// order, and a `[Profiles.<profile>.IgnoreMods]` section listing `ignore_folders`
/// — the mods the manager has disabled, so ModLoader skips their folders even
/// when they are physically present (a persistent `modloader/` install). All
/// other content is preserved, and `[Folder.Config]` is left alone — the profile
/// is activated per launch with `-modprof`. Returns `None` when nothing changes.
pub(crate) struct ModLoaderManagedProfileRender<'a>
{
    pub(crate) existing: Option<&'a str>,
    pub(crate) profile: &'a str,
    pub(crate) parent: &'a str,
    pub(crate) limit: i32,
    pub(crate) folder_priorities: &'a BTreeMap<String, i32>,
    pub(crate) ignore_folders: &'a [String],
    pub(crate) ignore_files: &'a [String],
}

pub(in crate::planning::content) fn ensure_profile_config_section(edit: ProfileConfigSectionEdit<'_>) -> RenderedProfileSection
{
    let text = edit.text;
    let profile = edit.profile;
    let parent = edit.parent;
    let mut header = "[Profiles.".to_string();
    header.push_str(profile);
    header.push_str(".Config]");
    let mut parents_line = "Parents = ".to_string();
    parents_line.push_str(parent);
    parents_line.push('\n');
    let has_section = text
        .lines()
        .any(|line| line.trim().eq_ignore_ascii_case(&header));
    if has_section
    {
        // The section is the manager's own: a Parents line an earlier render
        // wrote (another profile was active then) is brought up to date.
        return set_profile_config_parent(ProfileConfigSectionEdit { text, profile, parent });
    }
    if text.trim().is_empty()
    {
        return RenderedProfileSection { text: format!("{header}\n{parents_line}"), changed: true };
    }
    let mut out = text.trim_end().to_string();
    out.push_str("\n\n");
    out.push_str(&header);
    out.push('\n');
    out.push_str(&parents_line);
    return RenderedProfileSection { text: out, changed: true };
}

/// Replace this profile's `[Profiles.<profile>.<section>]` list block (e.g.
/// `IgnoreMods`, `IgnoreFiles`) with one listing `entries`, one bare glob per line
/// in ModLoader's list format. The block is dropped entirely when `entries` is
/// empty. Returns the text and whether it changed. Only this profile's own section
/// is touched; everything else is preserved verbatim.
pub(in crate::planning::content) struct RenderedProfileSection
{
    pub(in crate::planning::content) text: String,
    pub(in crate::planning::content) changed: bool,
}

pub(in crate::planning::content) struct ProfileListSectionEdit<'a>
{
    pub(in crate::planning::content) text: &'a str,
    pub(in crate::planning::content) profile: &'a str,
    pub(in crate::planning::content) section: &'a str,
    pub(in crate::planning::content) entries: &'a [String],
}

/// Raise `[Folder.Config] PriorityLimit` to `limit` when the ini allows less.
/// ModLoader reads the limit only there and clamps every priority to it, so a
/// profile spreading more folders than the limit allows collapsed neighbours
/// into ties, which ModLoader breaks by folder name instead of load order. A
/// higher limit the user set is kept.
pub(in crate::planning::content) fn raise_priority_limit(text: &str, limit: i32) -> RenderedProfileSection
{
    if modloader_priority_limit(text) >= limit
    {
        return RenderedProfileSection { text: text.to_string(), changed: false };
    }
    let value = limit.to_string();
    let raised = set_folder_config_value(FolderConfigEdit { text, key: "PriorityLimit", value: &value });
    return RenderedProfileSection { text: raised, changed: true };
}

/// Point an existing managed `[Profiles.<name>.Config]` section's `Parents`
/// at `parent`, adding the line when it is missing. A stale parent kept adding
/// its IgnoreMods and priorities to every later run of the profile.
pub(in crate::planning::content) fn set_profile_config_parent(edit: ProfileConfigSectionEdit<'_>) -> RenderedProfileSection
{
    let header = format!("[Profiles.{}.Config]", edit.profile);
    let wanted = format!("Parents = {}", edit.parent);
    let mut out: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut found = false;
    let mut changed = false;
    let mut header_at: Option<usize> = None;
    for line in edit.text.lines()
    {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']')
        {
            in_section = trimmed.eq_ignore_ascii_case(&header);
            out.push(line.to_string());
            if in_section && header_at.is_none()
            {
                header_at = Some(out.len());
            }
            continue;
        }
        let (key, value) = trimmed.split_once('=').unwrap_or((trimmed, ""));
        let is_parents_line = key.trim().eq_ignore_ascii_case("parents");
        if in_section && is_parents_line
        {
            found = true;
            if !value.trim().eq_ignore_ascii_case(edit.parent)
            {
                out.push(wanted.clone());
                changed = true;
                continue;
            }
        }
        out.push(line.to_string());
    }
    if !found
        && let Some(index) = header_at
    {
        out.insert(index, wanted);
        changed = true;
    }
    let mut text = out.join("\n");
    if edit.text.ends_with('\n')
    {
        text.push('\n');
    }
    return RenderedProfileSection { text, changed };
}

pub(in crate::planning::content) fn set_profile_list_section(edit: ProfileListSectionEdit<'_>) -> RenderedProfileSection
{
    let text = edit.text;
    let profile = edit.profile;
    let section = edit.section;
    let entries = edit.entries;
    let header = format!("[Profiles.{profile}.{section}]");
    // Drop any existing managed block (header + its body up to the next section),
    // preserving everything else.
    let mut out: Vec<String> = Vec::new();
    let mut skipping = false;
    for line in text.lines()
    {
        let trimmed = line.trim();
        let is_header = trimmed.starts_with('[') && trimmed.ends_with(']');
        if skipping
        {
            if is_header
            {
                skipping = false;
            }
            else
            {
                continue;
            }
        }
        if is_header && trimmed.eq_ignore_ascii_case(&header)
        {
            skipping = true;
            continue;
        }
        out.push(line.to_string());
    }
    if !entries.is_empty()
    {
        if out.last().map(|line| !line.trim().is_empty()).unwrap_or(false)
        {
            out.push(String::new());
        }
        out.push(header);
        for entry in entries
        {
            out.push(entry.clone());
        }
    }
    let mut result = out.join("\n");
    if !result.is_empty() && !result.ends_with('\n')
    {
        result.push('\n');
    }
    let changed = result.trim_end() != text.trim_end();
    return RenderedProfileSection { text: result, changed };
}

/// Ensure a `[Profiles.<profile>.Config]` section exists (creating it with
/// `Parents = parent` when absent, so ModLoader recognizes the profile). Returns
/// the text and whether it was changed.
pub(in crate::planning::content) struct ProfileConfigSectionEdit<'a>
{
    pub(in crate::planning::content) text: &'a str,
    pub(in crate::planning::content) profile: &'a str,
    pub(in crate::planning::content) parent: &'a str,
}
