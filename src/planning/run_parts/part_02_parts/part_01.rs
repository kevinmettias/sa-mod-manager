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
    let ini_limit = modloader_priority_limit(existing_ref);
    let FolderPriorities { priorities: mut folder_priorities, limit } =
        modloader_folder_priorities(context.entries, ini_limit)?;
    // Disabled modloader mods still sitting in `modloader/` (a persistent install)
    // are expressed as IgnoreMods so ModLoader skips them; never ignore a folder an
    // enabled mod is actively using.
    let mut ignore_folders =
        undeployed_modloader_folders(context.game_root, context.profile_name, &folder_priorities)?;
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
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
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
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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
    let ini_limit = super::content::modloader_priority_limit(existing);
    let FolderPriorities { priorities: mut folder_priorities, limit } =
        modloader_folder_priorities(&ordered, ini_limit)?;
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
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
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

/// Assign each modloader-sandboxed mod a ModLoader priority from its rank in the
/// (already load-order-sorted) profile: later mods get higher priority so they
/// win, matching how later mods overwrite in the manager's own materialize order.
/// Mods with no `modloader/<folder>` target contribute nothing.
fn modloader_folder_priorities(
    entries: &[ProfileModEntry],
    ini_limit: i32,
) -> Result<FolderPriorities, AppError>
{
    let mut mods_folders: Vec<BTreeSet<String>> = Vec::new();
    for entry in entries
    {
        // The profile entry decides whether the mod runs; mod.json's own flag
        // can still be true for a mod the user disabled only in this profile.
        if !entry.enabled
        {
            continue;
        }
        let config = read_mod_config_json(&entry.config)?;
        // A mod the run skips (disabled in its mod.json, or held for review)
        // gets no priority: ranked, its folder loaded wherever it already sat.
        if !is_mod_config_deployable(&config)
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
    // ModLoader clamps every priority to its limit; more folders than the
    // limit allows need a higher one, or neighbours tie (the render raises it).
    let limit = ini_limit.max(i32::try_from(count).unwrap_or(i32::MAX));
    let mut folder_priorities = BTreeMap::new();
    for (rank, folder) in ordered_folders.iter().enumerate()
    {
        let spread_priority_value = spread_priority(rank, count, limit);
        folder_priorities.insert(folder.clone(), spread_priority_value);
    }
    return Ok(FolderPriorities {
        priorities: folder_priorities,
        limit,
    });
}

/// The ModLoader priority of each of a profile's folders, and the
/// `PriorityLimit` that keeps them distinct: the ini's own, or the folder
/// count when there are more folders than it allows.
struct FolderPriorities
{
    priorities: BTreeMap<String, i32>,
    limit: i32,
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
