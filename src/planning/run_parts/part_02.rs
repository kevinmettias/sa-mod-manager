fn write_modloader_priorities_for_run(
    context: ModLoaderPriorityRunContext<'_>,
    journal: &mut fs::File,
) -> Result<(), AppError>
{
    let ini_path = context.game_root.join("modloader").join("modloader.ini");
    // The user's ini may be in their code page or UTF-16, with CRLF lines. It
    // is edited in place and written back the same way; one that cannot be
    // read is left alone, never replaced by a fresh file.
    let existing = if ini_path.exists()
    {
        match read_text_any_encoding_capped(&ini_path, MAX_CONTROL_FILE_BYTES)
        {
            Ok(read) => Some(read),
            Err(err) =>
            {
                log_warn!(
                    "leaving {} unchanged: it could not be read ({err}); the run's ModLoader settings are not applied",
                    ini_path.display()
                );
                return Ok(());
            }
        }
    }
    else
    {
        None
    };
    let encoding = existing
        .as_ref()
        .map(|(_, encoding)| *encoding)
        .unwrap_or(TextEncoding::Utf8);
    let existing: Option<String> = existing.map(|(text, _)| text);
    let existing_ref = existing.as_deref().unwrap_or("");
    let crlf = existing_ref.contains("\r\n");
    let limit = modloader_priority_limit(existing_ref);

    let mut folder_priorities = modloader_folder_priorities(context.entries, limit)?;
    // Disabled modloader mods still sitting in `modloader/` (a persistent install)
    // are expressed as IgnoreMods so ModLoader skips them; never ignore a folder an
    // enabled mod is actively using.
    let mut ignore_folders =
        disabled_modloader_folders(context.game_root, context.profile_name, &folder_priorities)?;
    let deployed_folders = deployed_modloader_folders(&context.game_root.join("modloader"));
    // Layer the profile's ModLoader priority-panel overrides on top of the
    // load-order-derived defaults: a positive value overrides that folder's
    // priority, while 0 disables it *in ModLoader* (via IgnoreMods) even though the
    // mod stays manager-enabled and its files are installed.
    let overrides =
        read_modloader_overrides(&state_directory(context.game_root), context.profile_name);
    for (folder, priority) in &overrides
    {
        let Some(key) = folder_priorities
            .keys()
            .find(|existing| existing.eq_ignore_ascii_case(folder))
            .cloned()
        else {
            if *priority <= 0
                && !ignore_folders
                    .iter()
                    .any(|ignored| ignored.eq_ignore_ascii_case(folder))
            {
                ignore_folders.push(folder.clone());
            }
            continue;
        };
        if *priority <= 0
        {
            folder_priorities.remove(&key);
            if !ignore_folders.iter().any(|folder| folder.eq_ignore_ascii_case(&key))
            {
                ignore_folders.push(key);
            }
        }
        else
        {
            let clamped_priority = (*priority).clamp(1, limit);
            folder_priorities.insert(key, clamped_priority);
        }
    }
    // ModLoader 0.3.9 dereferences an `IgnoreMods` entry that names no folder
    // and crashes during startup. An override can outlive the folder it was set
    // for (the mod was disabled before it was ever materialized), so drop those
    // entries at render time; they return automatically once the folder exists.
    ignore_folders.retain(|folder| {
        deployed_folders
            .iter()
            .any(|name| name.eq_ignore_ascii_case(folder))
    });
    // Per-file exclusion globs the profile declares (a hand-added `ignore_files`
    // list), mapped to ModLoader's own `[IgnoreFiles]` so one file can be hidden
    // inside a mod without editing the mod.
    let ignore_files = profile_ignore_files(context.game_root, context.profile_name)?;
    // Nothing to express: no managed priority and nothing to ignore (ignore
    // lists only mean something where ModLoader is installed). A profile whose
    // ModLoader mods are all disabled still needs its IgnoreMods written.
    let ignore_files_apply =
        !ignore_files.is_empty() && context.game_root.join("modloader").is_dir();
    if folder_priorities.is_empty()
        && ignore_folders.is_empty()
        && !ignore_files_apply
        && !context.activate
    {
        return Ok(());
    }
    let managed = modloader_managed_profile_name(context.profile_name);
    // Inherit the user's own active profile so their hand-set priorities and
    // ignore lists still apply; our section only layers the managed mods on top.
    // A managed profile must never parent itself (that happens when a previous
    // `--activate` left `Profile = SAMM_<same>`).
    let active = modloader_active_profile(existing_ref);
    let parent = if active.eq_ignore_ascii_case(&managed)
    {
        "Default".to_string()
    }
    else
    {
        active.clone()
    };
    let rendered = render_modloader_managed_profile(ModLoaderManagedProfileRender {
        existing: existing.as_deref(),
        profile: &managed,
        parent: &parent,
        limit,
        folder_priorities: &folder_priorities,
        ignore_folders: &ignore_folders,
        ignore_files: &ignore_files,
    });
    let needs_activation = context.activate && !active.eq_ignore_ascii_case(&managed);
    if rendered.is_none() && !needs_activation
    {
        return Ok(());
    }
    let mut rendered = rendered.unwrap_or_else(|| existing_ref.to_string());
    if needs_activation
    {
        rendered = set_folder_config_profile(&rendered, &managed);
    }
    // The renderers work line by line in LF; restore the file's own endings,
    // then its encoding. A name the encoding cannot hold leaves the file alone
    // rather than silently corrupting it.
    if crlf
    {
        rendered = rendered.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    let bytes = match encode_text_strict(&rendered, encoding)
    {
        Ok(bytes) => bytes,
        Err(err) =>
        {
            log_warn!(
                "leaving {} unchanged: the run's ModLoader settings cannot be written in its encoding ({err})",
                ini_path.display()
            );
            return Ok(());
        }
    };
    let mut copy_context = CopyJournalContext {
        game_root: context.game_root,
        backup_root: context.backup_root,
        journal,
    };
    return apply_generated_bytes_with_journal(&bytes, &ini_path, &mut copy_context);
}

/// Assign each modloader-sandboxed mod a ModLoader priority from its rank in the
/// (already load-order-sorted) profile: later mods get higher priority so they
/// win, matching how later mods overwrite in the manager's own materialize order.
/// Mods with no `modloader/<folder>` target contribute nothing.
fn modloader_folder_priorities(
    entries: &[ProfileModEntry],
    limit: i32,
) -> Result<BTreeMap<String, i32>, AppError>
{
    let mut mods_folders: Vec<BTreeSet<String>> = Vec::new();
    for entry in entries
    {
        let config = read_mod_config_json(&entry.config)?;
        if !config.enabled
        {
            continue;
        }
        let folders = modloader_folders_of(&config, &entry.root_overrides);
        if !folders.is_empty()
        {
            mods_folders.push(folders);
        }
    }

    let ordered_folders = solve_folder_order(&mods_folders)?;
    let count = ordered_folders.len();
    let mut folder_priorities = BTreeMap::new();
    for (rank, folder) in ordered_folders.iter().enumerate()
    {
        let spread_priority_value = spread_priority(rank, count, limit);
        folder_priorities.insert(folder.clone(), spread_priority_value);
    }
    return Ok(folder_priorities);
}

/// Folder names physically present under a `modloader/` directory. ModLoader
/// 0.3.9 crashes when `IgnoreMods` names a folder that is not there, so only
/// folders present at render time may be ignored; an override for a folder that
/// is added later takes effect on the next render.
fn deployed_modloader_folders(modloader_root: &Path) -> BTreeSet<String>
{
    let mut folders = BTreeSet::new();
    let Ok(entries) = fs::read_dir(modloader_root)
    else
    {
        return folders;
    };
    for entry in entries.flatten()
    {
        if entry
            .file_type()
            .map(|kind| kind.is_dir())
            .unwrap_or(false)
            && let Some(name) = entry.file_name().to_str()
        {
            folders.insert(name.to_string());
        }
    }
    return folders;
}

/// Render a profile's native ModLoader section into an existing `modloader.ini`
/// and activate it. Used by deployment engines that run from their own tree
/// (copy-on-write) instead of materializing into the base install.
/// The profile data a ModLoader ini render reads.
pub(crate) struct ModloaderRender<'a>
{
    pub(crate) entries: &'a [ProfileModEntry],
    pub(crate) folder_overrides: &'a BTreeMap<String, i32>,
    pub(crate) ignore_files: &'a [String],
    pub(crate) modloader_root: &'a Path,
}

pub(crate) fn render_profile_modloader_ini(
    existing: &str,
    profile_name: &str,
    render: ModloaderRender<'_>,
) -> Result<Option<String>, AppError>
{
    let ModloaderRender {
        entries,
        folder_overrides,
        ignore_files,
        modloader_root,
    } = render;
    let mut ordered: Vec<ProfileModEntry> = entries.to_vec();
    ordered.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let limit = super::content::modloader_priority_limit(existing);
    let mut folder_priorities = modloader_folder_priorities(&ordered, limit)?;
    let mut ignore_folders: Vec<String> = Vec::new();
    for (folder, priority) in folder_overrides
    {
        let Some(key) = folder_priorities
            .keys()
            .find(|existing| existing.eq_ignore_ascii_case(folder))
            .cloned()
        else {
            continue;
        };
        if *priority <= 0
        {
            folder_priorities.remove(&key);
            if !ignore_folders
                .iter()
                .any(|folder| folder.eq_ignore_ascii_case(&key))
            {
                ignore_folders.push(key);
            }
        }
        else
        {
            let clamped_priority = (*priority).clamp(1, limit);
            folder_priorities.insert(key, clamped_priority);
        }
    }
    for (folder, priority) in folder_overrides
    {
        if *priority <= 0
            && !ignore_folders
                .iter()
                .any(|ignored| ignored.eq_ignore_ascii_case(folder))
        {
            ignore_folders.push(folder.clone());
        }
    }
    let deployed_folders = deployed_modloader_folders(modloader_root);
    ignore_folders.retain(|folder| {
        deployed_folders
            .iter()
            .any(|name| name.eq_ignore_ascii_case(folder))
    });
    let managed = super::content::modloader_managed_profile_name(profile_name);
    let rendered = super::content::render_modloader_managed_profile(
        super::content::ModLoaderManagedProfileRender {
            existing: Some(existing),
            profile: &managed,
            parent: "Default",
            limit,
            folder_priorities: &folder_priorities,
            ignore_folders: &ignore_folders,
            ignore_files,
        },
    );
    return Ok(rendered.map(|text| {
        super::content::set_folder_config_profile(&text, &managed)
    }));
}

/// A named ordering rule between ModLoader folders. `above` must load after
/// `below` (higher priority number) for the rule to hold.
struct PriorityConstraint
{
    id: String,
    above_contains: String,
    below_contains: String,
}

/// Resolve the profile's load order into a folder order that satisfies the
/// priority constraints from the compatibility catalog, using a stable
/// topological sort so unrelated folders keep their relative order.
fn solve_folder_order(mods_folders: &[BTreeSet<String>]) -> Result<Vec<String>, AppError>
{
    let constraints: Vec<PriorityConstraint> = crate::workspace::priority_constraints()
        .into_iter()
        .map(|constraint| PriorityConstraint {
            id: constraint.id,
            above_contains: constraint.above,
            below_contains: constraint.below,
        })
        .collect();
    return solve_folder_order_with(mods_folders, &constraints);
}

/// The folder-index edges one priority constraint requires.
fn constraint_edges(
    constraint: &PriorityConstraint,
    original: &[String],
) -> Vec<(usize, usize)>
{
    let above_needle = constraint.above_contains.to_ascii_lowercase();
    let below_needle = constraint.below_contains.to_ascii_lowercase();
    let above: Vec<usize> = original
        .iter()
        .enumerate()
        .filter(|(_, folder)| folder.to_ascii_lowercase().contains(&above_needle))
        .map(|(idx, _)| idx)
        .collect();
    let below: Vec<usize> = original
        .iter()
        .enumerate()
        .filter(|(_, folder)| folder.to_ascii_lowercase().contains(&below_needle))
        .map(|(idx, _)| idx)
        .collect();
    let mut edges = Vec::new();
    for &above_idx in &above
    {
        for &below_idx in &below
        {
            if above_idx != below_idx
            {
                edges.push((below_idx, above_idx));
            }
        }
    }
    return edges;
}

fn solve_folder_order_with(
    mods_folders: &[BTreeSet<String>],
    constraints: &[PriorityConstraint],
) -> Result<Vec<String>, AppError>
{
    let mut original: Vec<String> = Vec::new();
    for folders in mods_folders
    {
        for folder in folders
        {
            if !original.iter().any(|existing| existing.eq_ignore_ascii_case(folder))
            {
                original.push(folder.clone());
            }
        }
    }
    if original.is_empty()
    {
        return Ok(original);
    }

    // Edges point from the folder that must load first to the one that must load
    // after it.
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for constraint in constraints
    {
        let constraint_edges_value = constraint_edges(constraint, &original);
        edges.extend(constraint_edges_value);
    }
    if edges.is_empty()
    {
        return Ok(original);
    }

    let count = original.len();
    let mut indegree = vec![0usize; count];
    for &(_, to) in &edges
    {
        indegree[to] += 1;
    }
    let mut emitted = vec![false; count];
    let mut order: Vec<String> = Vec::new();
    while order.len() < count
    {
        // Ready nodes keep their original position as the tiebreak, so a profile
        // without constraints is unchanged.
        let Some(next) = (0..count).find(|&idx| !emitted[idx] && indegree[idx] == 0) else {
            return Err(AppError::Usage(format!(
                "priority constraints are unsatisfiable (cycle) at {}; fix the profile load order",
                constraints
                    .first()
                    .map(|constraint| constraint.id.as_str())
                    .unwrap_or("priority constraints")
            )));
        };
        emitted[next] = true;
        order.push(original[next].clone());
        for &(from, to) in &edges
        {
            if from == next && !emitted[to]
            {
                indegree[to] = indegree[to].saturating_sub(1);
            }
        }
    }
    return Ok(order);
}

/// Folders of modloader mods the profile has **disabled**, so ModLoader can be
/// told to ignore them even when they persist on disk. Excludes any folder an
/// enabled mod uses, so a shared folder is never ignored out from under an active
/// mod. Reads the full (unfiltered) profile; a disabled entry whose config is
/// missing or unreadable is skipped rather than failing the run.
fn disabled_modloader_folders(
    game_root: &Path,
    profile_name: &str,
    enabled_priorities: &BTreeMap<String, i32>,
) -> Result<Vec<String>, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&profile_path)?;
    let enabled: BTreeSet<String> = enabled_priorities.keys().cloned().collect();
    let mut ignore: BTreeSet<String> = BTreeSet::new();
    for entry in &profile.mods
    {
        if entry.enabled
        {
            continue;
        }
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        for folder in modloader_folders_of(&config, &entry.root_overrides)
        {
            if !enabled.contains(&folder)
            {
                ignore.insert(folder);
            }
        }
    }
    return Ok(ignore.into_iter().collect());
}

/// Per-file exclusion globs declared by the profile's hand-added `ignore_files`
/// array (preserved verbatim in the profile's `extra` map). Each becomes a
/// `[Profiles.<name>.IgnoreFiles]` entry; ModLoader matches them against a file's
/// basename and its mod-relative path (`*`/`?` globs, case-insensitive). Absent or
/// malformed → no exclusions.
fn profile_ignore_files(game_root: &Path, profile_name: &str) -> Result<Vec<String>, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&profile_path)?;
    return Ok(extract_ignore_files(&profile.extra));
}

/// Pull a `["*.dff", …]` string array out of the profile's unmodeled `extra`,
/// trimming blanks. Anything that is not an array of string_list is ignored.
fn extract_ignore_files(extra: &BTreeMap<String, serde_json::Value>) -> Vec<String>
{
    return extra
        .get("ignore_files")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .collect()
        })
        .unwrap_or_default();
}

/// The `-modprof` profile name to activate for this run, or `None` when no
/// managed profile is present to activate. Decided by the just-written
/// `modloader.ini` itself — the presence of our `[Profiles.<name>.Priority]`
/// section is exactly the condition for activating it — so the launch argument
/// can never disagree with what was written, and an unreadable/absent ini simply
/// means "don't pass -modprof" (a no-op for the game either way).
/// Whether the user's launch args already pick a ModLoader mode (`-nomods`,
/// `-mod`, or `-modprof`). ModLoader treats these as mutually exclusive, so the
/// manager must not append its own `-modprof` on top — it would be ignored, and
/// silently overriding an explicit `-nomods` would be worse. Matched
/// case-insensitively, like ModLoader's own `_wcsicmp` parsing.
fn should_launch_args_select_modloader_mode(args: &[String]) -> bool
{
    return args.iter().any(|arg| {
        let arg = arg.trim();
        arg.eq_ignore_ascii_case("-nomods")
            || arg.eq_ignore_ascii_case("-mod")
            || arg.eq_ignore_ascii_case("-modprof")
    });
}

/// Append `-modprof <managed>` for a launch after a run, so ModLoader applies
/// the profile's managed section (priorities, IgnoreMods, IgnoreFiles) the run
/// wrote, unless the user's own arguments already choose a ModLoader mode
/// (`-nomods`, `-mod`, `-modprof` are mutually exclusive) or no managed section
/// was written. Every launch that follows a copy run goes through this.
pub(crate) fn add_modloader_profile_argument(
    game_root: &Path,
    profile_name: &str,
    launch_args: &mut Vec<String>,
)
{
    if should_launch_args_select_modloader_mode(launch_args)
    {
        return;
    }
    if let Some(managed) = modloader_run_profile(game_root, profile_name)
    {
        launch_args.push("-modprof".to_string());
        launch_args.push(managed);
    }
}

fn modloader_run_profile(game_root: &Path, profile_name: &str) -> Option<String>
{
    let managed = modloader_managed_profile_name(profile_name);
    let ini_path = game_root.join("modloader").join("modloader.ini");
    // Any managed content section counts: a profile whose ModLoader mods are
    // all disabled has an IgnoreMods section and no Priority section.
    let has_section = read_capped(&ini_path, MAX_CONTROL_FILE_BYTES)
        .map(|text| {
            ["Priority", "IgnoreMods", "IgnoreFiles"].iter().any(|section| {
                let header = format!("[Profiles.{managed}.{section}]");
                text.lines().any(|line| line.trim().eq_ignore_ascii_case(&header))
            })
        })
        .unwrap_or(false);
    return has_section.then_some(managed);
}

/// The `modloader/<folder>` sandbox folders a mod config installs into, after the
/// profile's per-root overrides are applied.
fn modloader_folders_of(
    config: &ModConfigJson,
    overrides: &BTreeMap<String, ProfileRootOverride>,
) -> BTreeSet<String>
{
    let roots = effective_install_roots(&config.install_roots, overrides);
    return roots
        .iter()
        .filter_map(|root| modloader_folder_from_target(&root.target))
        .collect();
}

#[cfg(test)]
mod tests
{
    include!("part_02_tests_01.rs");
    include!("part_02_tests_02.rs");

    #[test]
    fn prepare_run_defaults_to_materialize_only()
    {
        let options = PrepareRunOptions::default();
        assert!(!options.launch, "prepare-run must not auto-launch by default");
        assert!(options.modloader_profile);
    }
}
