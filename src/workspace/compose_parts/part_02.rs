
/// Build a package folder from files picked out of a profile's content: for
/// each target pattern, copy one mod's copy of every matching target into the
/// output tree at its game-relative path, and record where each byte came from.
/// This is the file-level composition step for remixing textures or any other
/// asset family; it never edits the source mods and the output is an ordinary
/// package the manager can import or wrap.
pub(crate) fn compose_package(
    game_root: &Path,
    options: &ComposeOptions,
) -> Result<ComposeReport, AppError>
{
    if options.picks.is_empty()
    {
        return Err(AppError::Usage(
            "compose needs at least one --take <target pattern>".to_string(),
        ));
    }
    let indexed = profile_mods(game_root, &options.profile)?;
    ensure_separate_compose_output(game_root, &options.output, &indexed)?;
    let index = profile_content_index(game_root, &options.profile, &indexed)?;
    let by_id: BTreeMap<String, &IndexedMod> = indexed
        .iter()
        .map(|indexed| (indexed.id.to_ascii_lowercase(), indexed))
        .collect();
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    let mut files: Vec<ComposedFile> = Vec::new();
    let mut unmatched = Vec::new();
    let mut written: BTreeSet<String> = BTreeSet::new();
    for pick in &options.picks
    {
        let matched: Vec<_> = match &pick.family
        {
            Some(family) =>
            {
                let Some(adapter) = adapter else {
                    return Err(AppError::Usage(
                        "compose --take-family needs a detected game install (no adapter found)"
                            .to_string(),
                    ));
                };
                index
                    .entries
                    .iter()
                    .filter(|entry| target_family(adapter, &entry.target) == Some(family.as_str()))
                    .collect()
            }
            None => index
                .entries
                .iter()
                .filter(|entry| is_winner_pattern_match(&pick.pattern, &entry.target))
                .collect(),
        };
        let skip_patterns: Vec<&String> = pick.skip.iter().chain(options.skips.iter()).collect();
        let matched: Vec<_> = matched
            .into_iter()
            .filter(|entry| {
                !skip_patterns
                    .iter()
                    .any(|pattern| is_winner_pattern_match(pattern, &entry.target))
            })
            .collect();
        if matched.is_empty()
        {
            let label = pick
                .family
                .as_ref()
                .map(|family| format!("family:{family}"))
                .unwrap_or_else(|| pick.pattern.clone());
            unmatched.push(label);
            continue;
        }
        for entry in matched
        {
            let provider = match &pick.from
            {
                Some(wanted) => entry
                    .providers
                    .iter()
                    .find(|provider| provider.eq_ignore_ascii_case(wanted))
                    .cloned(),
                // The file the profile deploys, winner rules applied.
                None => entry.deployed_winner().map(str::to_string),
            };
            let Some(provider) = provider else {
                let reason = match pick.from.as_deref()
                {
                    Some(wanted) => format!("not provided by {wanted}"),
                    None => "winner rules disagree, so the profile deploys no copy".to_string(),
                };
                unmatched.push(format!("{} ({reason})", entry.target));
                continue;
            };
            let Some(indexed_mod) = by_id.get(&provider.to_ascii_lowercase()) else {
                unmatched.push(format!("{} (provider {provider} is not indexed)", entry.target));
                continue;
            };
            let Some(source) = locate_source_for_target(indexed_mod, &entry.target) else {
                unmatched.push(format!("{} (source missing in {provider})", entry.target));
                continue;
            };
            if !written.insert(entry.target.to_ascii_lowercase())
            {
                // An earlier pick already took this target; first pick wins.
                continue;
            }
            files.push(ComposedFile {
                target: entry.target.clone(),
                mod_id: provider,
                source: source.display().to_string(),
            });
            if options.dry_run
            {
                continue;
            }
            let destination = options.output.join(relative_target_path(&entry.target)?);
            if let Some(parent) = destination.parent()
            {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&source, &destination)?;
        }
    }
    let manifest = sibling_manifest_path(&options.output);
    let report = ComposeReport {
        profile: options.profile.clone(),
        output: options.output.display().to_string(),
        manifest: manifest.display().to_string(),
        files,
        unmatched,
        dry_run: options.dry_run,
    };
    if !options.dry_run
    {
        fs::create_dir_all(&options.output)?;
        let manifest_text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize compose manifest: {err}")))?;
        write_text_atomic(&manifest, &format!("{manifest_text}\n"))?;
        // A README is documentation, so importing the composed folder ignores
        // it; the machine-readable manifest lives beside the folder instead.
        write_text_atomic(
            &options.output.join("README.txt"),
            &provenance_readme(&report),
        )?;
    }
    return Ok(report);
}

/// Refuse an output folder whose game-relative copies would land on the
/// game's own files (the output is the game root), in the manager's state, or
/// inside a source mod the composition reads, which compose never edits.
/// Paths are compared as the file system resolves them, so another spelling
/// of the same folder (`game/data/..`, another case on Windows, a link) is
/// the same folder. A folder of its own inside the game folder is allowed.
fn ensure_separate_compose_output(
    game_root: &Path,
    output: &Path,
    mods: &[IndexedMod],
) -> Result<(), AppError>
{
    let resolved = resolved_location(output);
    let refusal = |what: String| {
        return Err(AppError::Usage(format!(
            "compose output {} is {what}; choose a folder outside it",
            output.display()
        )));
    };
    if resolved == resolved_location(game_root)
    {
        return refusal("the game root itself".to_string());
    }
    if resolved.starts_with(resolved_location(&state_directory(game_root)))
    {
        return refusal("inside the manager state".to_string());
    }
    for indexed_mod in mods
    {
        if resolved.starts_with(resolved_location(&indexed_mod.source_root))
        {
            return refusal(format!("inside the source of mod {}", indexed_mod.id));
        }
    }
    return Ok(());
}

/// Where a path leads once the file system resolves it: absolute, the part
/// that exists in its stored spelling (links followed, case as on disk), and
/// the part still to be created appended with `.` and `..` applied.
fn resolved_location(path: &Path) -> PathBuf
{
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let components: Vec<Component<'_>> = absolute.components().collect();
    for existing in (1..=components.len()).rev()
    {
        let Ok(mut resolved) = components[..existing].iter().collect::<PathBuf>().canonicalize() else {
            continue;
        };
        for component in &components[existing..]
        {
            match component
            {
                Component::ParentDir =>
                {
                    resolved.pop();
                }
                Component::CurDir => {}
                other => resolved.push(other),
            }
        }
        return resolved;
    }
    return absolute;
}

/// The asset family of a target path, as the adapter defines it.
fn target_family(adapter: GameAdapterId, target: &str) -> Option<&'static str>
{
    let extension = target.rsplit('.').next().unwrap_or("");
    return adapter.asset_family(extension);
}

/// `<output>.compose.json`, beside the package folder.
fn sibling_manifest_path(output: &Path) -> PathBuf
{
    let name = output
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "compose".to_string());
    return output.with_file_name(format!("{name}.compose.json"));
}

/// Human-readable provenance written into the composed package.
fn provenance_readme(report: &ComposeReport) -> String
{
    let mut text = String::new();
    text.push_str("Composition provenance\n======================\n\n");
    text.push_str(&format!("profile: {}\n", report.profile));
    text.push_str(&format!("files: {}\n\n", report.files.len()));
    for file in &report.files
    {
        text.push_str(&format!("{} <- {}\n", file.target, file.mod_id));
    }
    if !report.unmatched.is_empty()
    {
        text.push_str("\nunmatched\n---------\n");
        for unmatched in &report.unmatched
        {
            text.push_str(&format!("{unmatched}\n"));
        }
    }
    text.push_str(&format!("\nmanifest: {}\n", report.manifest));
    return text;
}

/// A compose target as a relative path under the output package; absolute
/// paths and `..` segments are refused so a target can never escape it.
pub(crate) fn relative_target_path(target: &str) -> Result<PathBuf, AppError>
{
    let mut path = PathBuf::new();
    for part in target.replace('\\', "/").split('/')
    {
        if part.is_empty() || part == "."
        {
            continue;
        }
        if part == ".."
        {
            return Err(AppError::Usage(format!(
                "compose target `{target}` escapes the package root"
            )));
        }
        path.push(part);
    }
    if path.as_os_str().is_empty()
    {
        return Err(AppError::Usage(format!(
            "compose target `{target}` names no file"
        )));
    }
    return Ok(path);
}

/// The content index of a profile's mods (from [`profile_mods`]) with the
/// profile's `winners` rules applied, so each entry's winner is the provider a
/// run deploys.
pub(crate) fn profile_content_index(
    game_root: &Path,
    profile_name: &str,
    mods: &[IndexedMod],
) -> Result<ContentIndex, AppError>
{
    let mut index = build_content_index(mods);
    let profile_winner_map_value = super::compat::profile_winner_map(game_root, profile_name);
    index.apply_winner_rules(&profile_winner_map_value?);
    return Ok(index);
}

/// The profile's enabled mods with their roots, in load order.
pub(crate) fn profile_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&path)?;
    profile.mods.retain(|entry| entry.enabled);
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let skip_files = crate::planning::profile_skip_files(&profile);
    let mut indexed = Vec::new();
    for entry in profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        // A mod the run skips copies nothing: it provides no config.
        if !crate::planning::is_mod_config_deployable(&config)
        {
            continue;
        }
        let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        indexed.push(IndexedMod {
            id: config.id,
            skip_files: skip_files.clone(),
            source_root,
            roots,
        });
    }
    return Ok(indexed);
}
