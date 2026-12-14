
#[derive(Deserialize)]
struct WrapManifestFile
{
    #[serde(default, alias = "install")]
    install_roots: Vec<WrapInstallRootFile>,
    /// The game the roots were made for, when the manager wrote the wrap.
    #[serde(default)]
    game: Option<String>,
}

#[derive(Deserialize)]
struct WrapInstallRootFile
{
    source: String,
    target: String,
    #[serde(default = "default_manifest_kind")]
    kind: String,
    #[serde(default)]
    optional: bool,
    #[serde(default = "is_default_manifest_enabled")]
    enabled: bool,
    #[serde(default)]
    notes: Vec<String>,
}

fn is_default_manifest_enabled() -> bool
{
    return true;
}

fn manifest_install_root_from_json(root: WrapInstallRootFile) -> ManifestInstallRoot
{
    return ManifestInstallRoot {
        source: normalize_path(&root.source),
        target: normalize_path(&root.target),
        kind: target_kind_from_manifest(&root.kind).unwrap_or(TargetKind::ModLoader),
        optional: root.optional,
        enabled: root.enabled,
        notes: root.notes,
    };
}

fn target_kind_from_manifest(kind: &str) -> Option<TargetKind>
{
    return match kind.to_ascii_lowercase().as_str()
    {
        "modloader" => Some(TargetKind::ModLoader),
        "cleo" => Some(TargetKind::Cleo),
        "cleo_text" => Some(TargetKind::CleoText),
        "cleo_plugins" | "cleo_plugin" => Some(TargetKind::CleoPlugin),
        "cleo_modules" | "cleo_module" => Some(TargetKind::CleoModules),
        "cleo_saves" | "cleo_save" => Some(TargetKind::CleoSaves),
        "asi" | "plugin" => Some(TargetKind::Asi),
        "scripts" | "script" => Some(TargetKind::Scripts),
        "bootstrap" | "runtime" => Some(TargetKind::Bootstrap),
        "direct" | "directmanaged" | "direct_managed" | "direct-managed" => {
            Some(TargetKind::DirectManaged)
        }
        _ => None,
    };
}

/// A document whose opening lines declare installation instructions is a
/// readme even when its name does not say so (`informations.txt`, mangled or
/// non-Latin names). The probe reads at most this much of a document.
const README_PROBE_MAX_BYTES: usize = 64 * 1024;
/// How many unnamed documents may be probed when reads are in-process zip
/// reads, and when each read costs an external 7-Zip extraction.
const README_PROBE_LIMIT: usize = 512;
const README_PROBE_LIMIT_ARCHIVE: usize = 12;

fn classify_entries(report: &mut PackageReport)
{
    let mut roots: BTreeMap<String, InstallCandidate> = BTreeMap::new();
    let mut state = EntryClassificationState::default();
    // Placement overrides that are adapter-specific: scripts/ () for GTA IV/V and
    // Mods/ trees for Saints Row.
    let adapter = discover_install_at(&report.game_root).map(|install| install.adapter);

    let mut probes_left = if is_package_reads_in_process(&report.package)
    {
        README_PROBE_LIMIT
    }
    else
    {
        README_PROBE_LIMIT_ARCHIVE
    };
    let mut promoted_readmes: Vec<String> = Vec::new();
    for entry in &report.entries
    {
        if should_probe_document(entry, &mut probes_left)
            && is_document_declaring_installation(&report.package, &entry.path)
        {
            promoted_readmes.push(entry.path.clone());
        }
        classify_package_entry(entry, &mut roots, &mut state, adapter);
    }
    // Instruction documents found by content go first: they are the documents
    // that say how to install, and the readme sample below is bounded.
    let mut readmes = promoted_readmes;
    for path in state.readmes
    {
        if !readmes.contains(&path)
        {
            readmes.push(path);
        }
    }
    state.readmes = readmes;
    mark_loader_distribution(&mut roots, &report.entries, adapter);
    mark_plugin_config_siblings(&mut roots, &report.entries);
    mark_named_option_folders(&report.entries, &mut state);
    mark_variant_option_groups(&report.entries, &mut state);
    mark_replace_only_delivery_hint(&report.entries, adapter, &mut state);
    split_translation_container_candidates(&report.entries, &mut roots, &mut state);
    let variant_tokens = adapter
        .map(GameAdapterId::variant_folder_tokens)
        .unwrap_or(&[]);
    mark_edition_option_families(&report.entries, variant_tokens, &mut state);
    mark_shared_payload_options(&roots, variant_tokens, &mut state);
    mark_identical_payload_siblings(&report.entries, adapter, &mut state);
    release_own_architecture_build(adapter, &mut state);
    let preset_choices = crate::planning::graphics_overlay::mark_graphics_overlay_root_files(&report.entries, &mut roots);
    state.option_roots.extend(preset_choices);

    report.readmes = state.readmes;
    report.component_paths = state.component_paths;
    report.context_hints = state.context_hints;
    report.risks = state.risks;
    report.install_candidates = roots.into_values().collect();
    report.option_groups = state.option_roots.into_iter().collect();
}

fn should_probe_document(entry: &PackageEntry, probes_left: &mut usize) -> bool
{
    let probe_budget_available = !entry.is_dir
        && *probes_left > 0
        && entry.size <= README_PROBE_MAX_BYTES as u64;
    if !probe_budget_available
    {
        return false;
    }
    let name = file_name(&entry.path.to_ascii_lowercase()).to_string();
    // Probe only text documents that carry no readme keyword: a readme is
    // already collected, and license prose is never installation guidance.
    let probeable_document = !is_readme_name(&name)
        && is_text_document_name(&name)
        && !is_legal_document_name(&name);
    if !probeable_document
    {
        return false;
    }
    *probes_left -= 1;
    return true;
}

fn is_document_declaring_installation(package: &Path, path: &str) -> bool
{
    let Ok(Some(head)) = read_package_text_file(package, path, README_PROBE_MAX_BYTES) else {
        return false;
    };
    let lower = head.to_ascii_lowercase();
    return lower.contains("installation")
        || lower.contains("how to install")
        || lower.contains("instructions");
}

/// Option folders named by their own path, including folders implied only by a
/// file's path: a zip need not store directory entries, so name-based option
/// detection must not depend on how the archive was written.
fn mark_named_option_folders(entries: &[PackageEntry], state: &mut EntryClassificationState)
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
fn mark_variant_option_groups(entries: &[PackageEntry], state: &mut EntryClassificationState)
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
            let folder = parts[index];
            let key = variant_family_key(folder);
            let parent = parts[..index].join("/");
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
fn mark_replace_only_delivery_hint(
    entries: &[PackageEntry],
    adapter: Option<GameAdapterId>,
    state: &mut EntryClassificationState,
)
{
    let addon_dlc = adapter
        .map(|adapter| adapter.has_add_on_delivery_support())
        .unwrap_or(false);
    if !addon_dlc
    {
        return;
    }
    let mut families: BTreeMap<String, (bool, bool)> = BTreeMap::new();
    for path in package_folder_paths(entries)
    {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let Some(name) = parts.last() else {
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
        let parent = parts[..parts.len() - 1].join("/");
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
fn mark_edition_option_families(
    entries: &[PackageEntry],
    variant_tokens: &[&str],
    state: &mut EntryClassificationState,
)
{
    let mut families: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in package_folder_paths(entries)
    {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let Some(name) = parts.last() else {
            continue;
        };
        if !variant_tokens
            .iter()
            .any(|token| token.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let ancestors = &parts[..parts.len().saturating_sub(1)];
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

fn is_option_like_segment(segment: &str) -> bool
{
    let lower = segment.to_ascii_lowercase();
    return lower.contains("option") || is_conditional_folder_name(&lower);
}

/// Payload folders with the same file names are complete alternatives: each
/// becomes an option group, skipped until included. A strict-subset sibling is
/// an overlay (a bonus/upscaled copy) unless its name marks an edition or
/// version. Adapter game-variant folders (`IV/`, `EFLC/`, `TBoGT/`) are
/// cumulative parts of one install, never a choice.

fn mark_shared_payload_options(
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
