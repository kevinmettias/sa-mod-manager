
/// Whether a candidate's file names are a strict subset of another candidate's
/// in the same shared-name family: an overlay of the same files rather than a
/// different complete choice.
fn is_overlay_source(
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

fn classify_package_entry(
    entry: &PackageEntry,
    roots: &mut BTreeMap<String, InstallCandidate>,
    state: &mut EntryClassificationState,
    adapter: Option<GameAdapterId>,
)
{
    let path = normalize_path(&entry.path);
    let lower = path.to_ascii_lowercase();
    let name = file_name(&lower);

    if !entry.is_dir && is_readme_name(name)
    {
        let readme_path = entry.path.clone();
        state.readmes.push(readme_path);
    }

    classify_component(&lower, &mut state.component_paths);
    classify_context(&lower, &mut state.context_hints);
    classify_risk(&lower, &mut state.risks);
    classify_install_candidate(
        CandidateView {
            entry,
            path: &path,
            adapter,
        },
        roots,
        state,
    );
}

/// One entry being classified, with the adapter context.
struct CandidateView<'a>
{
    entry: &'a PackageEntry,
    path: &'a str,
    adapter: Option<GameAdapterId>,
}

fn classify_install_candidate(
    candidate: CandidateView<'_>,
    roots: &mut BTreeMap<String, InstallCandidate>,
    state: &mut EntryClassificationState,
)
{
    let CandidateView {
        entry,
        path,
        adapter,
    } = candidate;
    // Example/template/docs folders carry reference material, not payload; a
    // readme root or detector must not install them.
    if is_documentation_path(path)
    {
        return;
    }
    // Uninstall content restores the game's originals; installing it would undo
    // the mod. It is reported as a removal step, never planned as a root.
    if is_uninstall_path(path)
    {
        return;
    }
    if entry.is_dir
    {
        if let Some(option) = detect_option_group(path)
        {
            state.option_roots.insert(option);
        }
        return;
    }

    let gta_scripts = adapter
        .map(|adapter| adapter.has_scripts_folder())
        .unwrap_or(false);
    // One scripts root, regardless of file type, so the whole folder lands in
    // scripts/ instead of being classified as ModLoader content; under a
    // release wrapper folder too.
    if gta_scripts && let Some(source_root) = scripts_source_root(path)
    {
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::Scripts);
        let mut notes = BTreeSet::new();
        notes.insert("GTA scripts load from the scripts/ folder".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root,
                target_strategy: "scripts folder".to_string(),
                file_count: 1,
                total_bytes: entry.size,
                component_paths,
                notes,
                file_paths: vec![path.to_string()],
            },
        );
        return;
    }
    let saints_row = adapter
        .map(|adapter| adapter.is_mods_folder_mod_root())
        .unwrap_or(false);
    // SR2's Juiced patch loads each Mods/<mod> as one mod; keep that root so
    // a package's Mods tree is preserved, under a release wrapper folder too.
    if saints_row && let Some(source_root) = mods_source_root(path)
    {
        let mut notes = BTreeSet::new();
        notes.insert("Saints Row mods load from Mods/<mod>".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root,
                target_strategy: "mods folder".to_string(),
                file_count: 1,
                total_bytes: entry.size,
                component_paths: BTreeSet::new(),
                notes,
                file_paths: vec![path.to_string()],
            },
        );
        return;
    }

    if let Some(candidate) = detect_install_candidate(path, entry.size, adapter)
    {
        merge_install_candidate(roots, candidate);
    }
}

/// `[<wrapper>/]scripts` for a path inside a GTA IV/V `scripts/` folder, in
/// the package's own spelling, or `None` outside one. Only a top-level
/// `scripts/` was recognised, so a release wrapping the folder fell to the
/// wrapper fallback and installed as `<game>/<wrapper>/`, where no script hook
/// loads it. The root was also always spelled `scripts`, which names no files
/// of a package whose folder is `Scripts/`.
fn scripts_source_root(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let scripts = parts.iter().position(|part| part.eq_ignore_ascii_case("scripts"))?;
    return Some(parts[..=scripts].join("/"));
}

/// `[<wrapper>/]Mods/<mod>` for a path inside a Saints Row `Mods/` tree,
/// preserving case, or `None` outside one. Release archives often wrap their
/// tree in a folder named after the release; only a top-level `Mods/` was
/// recognised, so a wrapped mod was planned as loose files in the game folder
/// (SR3) or not at all (SR2).
fn mods_source_root(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let mods = parts.iter().position(|part| part.eq_ignore_ascii_case("mods"))?;
    let end = (mods + MIN_PATH_PARTS).min(parts.len());
    return Some(parts[..end].join("/"));
}

/// A plugin's own config shares its file stem (`SkyGfx.asi` beside
/// `skygfx.ini`, `ZolikaPatch.asi` beside `ZolikaPatch.ini`). Such a file must
/// follow the plugin; left uncovered it became a `manual placement` entry even
/// though the plugin already has a placement rule. The stem match is generic
/// and adapter-neutral.
fn mark_plugin_config_siblings(
    roots: &mut BTreeMap<String, InstallCandidate>,
    entries: &[PackageEntry],
)
{
    let mut plugin_stems: BTreeSet<String> = BTreeSet::new();
    let mut covered: BTreeSet<String> = BTreeSet::new();
    for candidate in roots.values()
    {
        for file in &candidate.file_paths
        {
            let path = normalize_path(file).to_ascii_lowercase();
            covered.insert(path.clone());
            let name = path.rsplit('/').next().unwrap_or(&path);
            if let Some(stem) = plugin_stem(name)
            {
                plugin_stems.insert(stem.to_string());
            }
        }
    }
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let lower = path.to_ascii_lowercase();
        let name = lower.rsplit('/').next().unwrap_or(&lower);
        let Some(stem) = plugin_config_stem(name) else {
            continue;
        };
        let has_cleo_sibling = has_cleo_script_beside(entries, &lower, None);
        if covered.contains(&lower)
        {
            // A coarse folder candidate can own a config that belongs beside a
            // CLEO script or its own plugin elsewhere; move it out of the
            // coarse root, which would otherwise install around it.
            let belongs_elsewhere = has_cleo_sibling || has_plugin_beside(entries, &lower, stem);
            if !belongs_elsewhere || !try_detach_config_from_coarse(roots, &lower, entry.size)
            {
                continue;
            }
        }
        let stem = matching_plugin_stem(&plugin_stems, stem);
        if stem.is_none() && !has_cleo_sibling
        {
            continue;
        }
        // A stem shared with a CLEO script (not only an ASI/DLL) means the
        // config is that script's: `Enhance ParticleTXD.ini` beside
        // `Enhance ParticleTXD (Junior_Djjr).cs` is read by the script from
        // `CLEO/`, so it follows CLEO rather than the ASI placement rule.
        let cleo_config = match &stem
        {
            Some(stem) => has_cleo_script_beside(entries, &lower, Some(stem)),
            None => has_cleo_sibling,
        };
        // An option variant often mirrors the game tree
        // ("(settings)/2- Medium/CLEO/Urbanize/Urbanize.ini"). Copying the
        // leaf's parent drops the mirror path, so copy the variant root that
        // contains the tree instead; the game-tree folders keep their names.
        let mirror = game_tree_mirror(&path);
        let source_root = match &mirror
        {
            Some(mirror) => mirror.source.clone(),
            None if path.contains('/') =>
            {
                path.rsplit_once('/')
                    .map(|(parent, _)| parent)
                    .unwrap_or(&path)
                    .to_string()
            }
            None => path.clone(),
        };
        let mut component_paths = BTreeSet::new();
        match &mirror
        {
            Some(mirror) =>
            {
                component_paths.extend(mirror.component);
            }
            None if !cleo_config =>
            {
                component_paths.insert(Component::Asi);
            }
            None =>
            {
                component_paths.insert(Component::Cleo);
            }
        }
        let mut notes = BTreeSet::new();
        if cleo_config
        {
            notes.insert("CLEO config stays beside its script".to_string());
        }
        else if let Some(stem) = &stem
        {
            notes.insert(format!("Config follows its matching plugin `{stem}`"));
        }
        merge_install_candidate(
            roots,
            InstallCandidate {
                target_strategy: matching_candidate_strategy(roots, &source_root).unwrap_or_else(
                    || mirror.as_ref().map(|mirror| mirror.strategy.clone()).unwrap_or_else(
                        || {
                            if cleo_config
                            {
                                "CLEO or game root".to_string()
                            }
                            else
                            {
                                "same target as plugin".to_string()
                            }
                        },
                    ),
                ),
                source_root,
                file_count: 1,
                total_bytes: entry.size,
                component_paths,
                notes,
                file_paths: vec![path.clone()],
            },
        );
    }
}

/// Whether a CLEO script in this config's folder shares the given stem (or
/// any CLEO script when `stem` is None).
fn has_cleo_script_beside(entries: &[PackageEntry], file_lower: &str, stem: Option<&str>) -> bool
{
    return has_file_beside(entries, file_lower, |name| {
        has_cleo_script_extension(name) && stem.is_none_or(|stem| plugin_stem(name) == Some(stem))
    });
}

/// Whether the config's own plugin (an ASI, DLL or CLEO script sharing its
/// file stem) sits in the same folder.
fn has_plugin_beside(entries: &[PackageEntry], file_lower: &str, stem: &str) -> bool
{
    return has_file_beside(entries, file_lower, |name| plugin_stem(name) == Some(stem));
}

/// Remove a config file from a coarse folder candidate so it can be placed
/// beside its CLEO script or plugin. Returns false when no coarse root owns
/// it or it already sits under its own parent.
fn try_detach_config_from_coarse(
    roots: &mut BTreeMap<String, InstallCandidate>,
    file_lower: &str,
    size: u64,
) -> bool
{
    let Some((parent, _)) = file_lower.rsplit_once('/') else
    {
        return false;
    };
    let mut emptied: Option<String> = None;
    let mut detached = false;
    for (key, candidate) in roots.iter_mut()
    {
        let owns = candidate
            .file_paths
            .iter()
            .any(|file| normalize_path(file).to_ascii_lowercase() == file_lower);
        if !owns || candidate.source_root.eq_ignore_ascii_case(parent)
        {
            continue;
        }
        candidate
            .file_paths
            .retain(|file| normalize_path(file).to_ascii_lowercase() != file_lower);
        candidate.file_count = candidate.file_count.saturating_sub(1);
        candidate.total_bytes = candidate.total_bytes.saturating_sub(size);
        if candidate.file_paths.is_empty()
        {
            emptied = Some(key.clone());
        }
        detached = true;
        break;
    }
    // A candidate the config was the only file of has nothing left to
    // install; kept, the planner split it around the plugin's root into the
    // loose files beside it, and a readme installed as a ModLoader mod.
    if let Some(key) = emptied
    {
        roots.remove(&key);
    }
    return detached;
}

/// The destination strategy an existing candidate already uses for a source
/// folder. A config discovered later in that folder joins the folder's plan
/// instead of creating a second root that the planner then has to absorb.
fn matching_candidate_strategy(
    roots: &BTreeMap<String, InstallCandidate>,
    source: &str,
) -> Option<String>
{
    return roots
        .values()
        .find(|candidate| candidate.source_root == source)
        .map(|candidate| candidate.target_strategy.clone());
}

/// A package that ships the Mod Loader runtime itself (`modloader.asi` beside
/// `modloader/.data`) is a runtime distribution, not a mod: the tree holds the
/// loader's own plugins and config templates, read from the game's `modloader/`
/// folder. A package sandbox would put them where the loader never looks.
fn mark_loader_distribution(
    roots: &mut BTreeMap<String, InstallCandidate>,
    entries: &[PackageEntry],
    adapter: Option<GameAdapterId>,
)
{
    let is_loader_file = |entry: &PackageEntry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return !entry.is_dir && path.starts_with("modloader/");
    };
    let has_asi = entries.iter().any(|entry| {
        return !entry.is_dir && normalize_path(&entry.path).eq_ignore_ascii_case("modloader.asi");
    });
    // A pack that bundles the loader beside its own `modloader/<mod>` content
    // still sandboxes that content; only a pure runtime tree is global. A file
    // loose in `modloader/` (its `modloader.ini`, a log) is the loader's own:
    // ModLoader loads mods only from folders there.
    let runtime_only = entries.iter().all(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        let Some(rest) = path.strip_prefix("modloader/") else {
            return true;
        };
        return match rest.split_once('/')
        {
            Some((child, _)) => matches!(child, ".data" | ".profiles"),
            None => !entry.is_dir || matches!(rest, ".data" | ".profiles"),
        };
    });
    let is_distribution = adapter == Some(GameAdapterId::GtaSa) && has_asi && runtime_only;
    if !is_distribution
    {
        return;
    }
    roots.retain(|_, candidate| {
        let source = normalize_path(&candidate.source_root).to_ascii_lowercase();
        return source != "modloader" && !source.starts_with("modloader/");
    });
    let files: Vec<&PackageEntry> = entries.iter().filter(|entry| is_loader_file(entry)).collect();
    merge_install_candidate(
        roots,
        InstallCandidate {
            source_root: "modloader".to_string(),
            target_strategy: "loader root".to_string(),
            file_count: files.len(),
            total_bytes: files.iter().map(|entry| entry.size).sum(),
            component_paths: BTreeSet::from([Component::ModLoader]),
            notes: BTreeSet::from([
                "Mod Loader's own global tree; the loader reads it from `modloader/`".to_string(),
            ]),
            file_paths: files.iter().map(|entry| normalize_path(&entry.path)).collect(),
        },
    );
}

fn has_line_token(needle: LineNeedle<'_>) -> bool
{
    let line = needle.line;
    let token = needle.needle;
    return line
        .split_whitespace()
        .map(trim_name_edges)
        .any(|part| part == token)
        || line.contains(&format!(" {token} "));
}

fn merge_install_candidate(
    roots: &mut BTreeMap<String, InstallCandidate>,
    candidate: InstallCandidate,
)
{
    // Keyed by source *and* destination: two detectors can classify different
    // files inside one folder toward different places (a CLEO script beside
    // CLEO text, an ASI beside its root-level config). Collapsing those by
    // source alone loses the finer destination and strands files in the wrong
    // root.
    let key = format!("{}\u{1f}{}", candidate.source_root, candidate.target_strategy);
    roots
        .entry(key)
        .and_modify(|existing| {
            existing.file_count += candidate.file_count;
            existing.total_bytes += candidate.total_bytes;
            let component_paths = candidate.component_paths.clone();
            existing.component_paths.extend(component_paths);
            let notes = candidate.notes.clone();
            existing.notes.extend(notes);
            existing.file_paths.extend(candidate.file_paths.iter().cloned());
        })
        .or_insert(candidate);
}

/// Whether a file in the same folder as `file_lower` has a matching name.
fn has_file_beside(entries: &[PackageEntry], file_lower: &str, matches: impl Fn(&str) -> bool) -> bool
{
    let Some((folder, _)) = file_lower.rsplit_once('/') else
    {
        return false;
    };
    return entries.iter().filter(|entry| !entry.is_dir).any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return path.rsplit_once('/').is_some_and(|(other, name)| other == folder && matches(name));
    });
}
