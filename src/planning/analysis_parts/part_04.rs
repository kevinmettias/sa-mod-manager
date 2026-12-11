/// Alternate-name matching needs two members; a token pair comparison spans
/// two tokens; a path has at least two parts.
const MIN_FOLDERS: usize = 2;
const TOKEN_PAIR: usize = 2;
const MIN_EFFECTIVE: usize = 2;
const MIN_PATH_PARTS: usize = 2;

fn has_game_root_mention(line: &str) -> bool
{
    return line.contains("game root")
        || line.contains("root folder")
        || line.contains("root directory")
        || line.contains("main folder")
        || line.contains("main directory")
        || line.contains("install folder")
        || line.contains("installation folder")
        || line.contains("install directory")
        || line.contains("installation directory")
        || line.contains("game folder")
        || line.contains("game directory")
        || line.contains("gta folder")
        || line.contains("gta directory")
        || line.contains("gta sa folder")
        || line.contains("gta sa directory")
        || line.contains("gta san andreas folder")
        || line.contains("gta san andreas directory")
        || line.contains("folder with the game")
        || line.contains("folder where gta sa exe")
        || line.contains("directory where gta sa exe")
        || line.contains("folder with gta sa exe")
        || line.contains("gta sa exe")
        || line.contains("carpeta del juego")
        || line.contains("directorio del juego")
        || line.contains("pasta do jogo")
        || line.contains("diretorio do jogo")
        || line.contains("folderu gry")
        || line.contains("katalogu gry")
        || line.contains("papku s igroy")
        || line.contains("papka igry")
        || has_main_qualifier_folder_mention(line);
}

/// "main <qualifier> folder/directory" names the game root when the qualifier
/// is a short game-title phrase ("main GTA V folder", "main game directory").
/// A qualifier naming a game subfolder ("main mods folder") keeps its own
/// meaning, so it is not treated as the root.
fn has_main_qualifier_folder_mention(line: &str) -> bool
{
    const MAX_QUALIFIER_WORDS: usize = 3;
    let subfolder_words = [
        "data", "models", "text", "anim", "audio", "cleo", "modloader", "mods", "scripts",
        "plugins", "update",
    ];
    let words: Vec<&str> = line.split_whitespace().collect();
    for (index, word) in words.iter().enumerate()
    {
        if *word != "main"
        {
            continue;
        }
        let mut names_folder = false;
        let mut names_subfolder = false;
        for qualifier in words.iter().skip(index + 1).take(MAX_QUALIFIER_WORDS)
        {
            if matches!(*qualifier, "folder" | "directory")
            {
                names_folder = true;
                break;
            }
            names_subfolder = names_subfolder || subfolder_words.contains(qualifier);
        }
        if names_folder && !names_subfolder
        {
            return true;
        }
    }
    return false;
}

struct GameAssetFolderMention<'a>
{
    line: &'a str,
    folder: &'a str,
}

fn has_game_asset_folder_mention(mention: GameAssetFolderMention<'_>) -> bool
{
    let line = mention.line;
    let folder = mention.folder;
    return has_line_token(LineNeedle { line, needle: folder })
        && (line.contains("folder") || line.contains("directory") || line.contains("copy"));
}

/// The game asset folders a line names as sources. A line naming several
/// ("models,anim,data folders") is one sentence with several sources and must
/// not be reduced to a single source/target pair.
fn asset_folders_named_in_line(line: &str) -> Vec<&'static str>
{
    return ["models", "data", "text", "anim", "audio"]
        .into_iter()
        .filter(|folder| {
            has_game_asset_folder_mention(GameAssetFolderMention { line, folder })
        })
        .collect();
}

struct LineNeedle<'a>
{
    line: &'a str,
    needle: &'a str,
}

fn has_line_path(line_path: LinePath<'_>) -> bool
{
    let line = line_path.line;
    let path = line_path.path;
    if has_line_token(LineNeedle { line, needle: path })
    {
        return true;
    }
    // Only a multi-segment path can be written with spaces between its
    // segments. A one-word name must be a whole token: "mod" is not present
    // because the line says "modloader".
    if !path.contains('/')
    {
        return false;
    }
    let path_words = path.replace('/', " ");
    return line.contains(&path_words);
}

fn folder_holds_named_file(folder: &str, files: &[String]) -> bool
{
    let prefix = format!("{}/", folder.to_ascii_lowercase());
    return files
        .iter()
        .any(|path| path.to_ascii_lowercase().starts_with(&prefix));
}

fn mentions_name(line: &str, name: &str) -> bool
{
    let words = name_words(&name.to_ascii_lowercase());
    return !words.is_empty() && has_line_token(LineNeedle { line, needle: &words });
}

/// Whether the line names the stem as a whole word. Short stems are ordinary
/// words (`wad`, `hud`) and match prose too readily.
fn mentions_file_stem(line_lower: &str, stem: &str) -> bool
{
    const MIN_EVIDENCE_STEM_CHARS: usize = 5;
    if stem.len() < MIN_EVIDENCE_STEM_CHARS
    {
        return false;
    }
    let is_boundary = |character: Option<char>| {
        character.is_none_or(|character| !character.is_ascii_alphanumeric())
    };
    let mut start = 0;
    while let Some(position) = line_lower[start..].find(stem)
    {
        let index = start + position;
        let before = line_lower[..index].chars().next_back();
        let after = line_lower[index + stem.len()..].chars().next();
        if is_boundary(before) && is_boundary(after)
        {
            return true;
        }
        start = index + stem.len();
    }
    return false;
}

/// Whether the line names this entry: `Some(true)` when it names the file
/// itself, `Some(false)` when it names only a folder containing it. An
/// extensionless file's name is an ordinary word in the line ("WEAPONS" in
/// "weapons.img"), so only a folder name may claim it.
fn archive_entry_names(line_lower: &str, path_lower: &str) -> Option<bool>
{
    let has_extension = path_lower
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(stem, extension)| !stem.is_empty() && !extension.is_empty());
    let names_file = has_extension && mentions_file_stem(line_lower, &file_stem(path_lower));
    let names_folder = names_containing_folder(line_lower, path_lower);
    if !names_file && !names_folder
    {
        return None;
    }
    return Some(names_file);
}

/// Whether the line actually moves content into an archive. A step header
/// ("Open weapons.img located in …") names one but does not copy into it; only
/// a transfer verb makes a claim.
fn claims_archive_content(line_lower: &str) -> bool
{
    let verbs = [
        "drag", "drop", "copy", "install", "put", "place", "move", "transfer", "import",
    ];
    return verbs.iter().any(|verb| line_lower.contains(verb));
}

/// The destination archive of a claim: the archive a step header opened, when
/// the line says "into the archive"; otherwise the archive token named on the
/// line itself.
fn archive_claim_destination(context: &ReadmeLineContext, line_lower: &str) -> Option<String>
{
    let names_the_archive = line_lower.contains("into the archive");
    if names_the_archive
    {
        if let Some(step) = &context.step_archive
        {
            return Some(step.clone());
        }
    }
    return archive_destination_token(&context.original);
}

/// A line telling the reader to run a batch/shell installer is a manual step,
/// not a copy: the manager never runs scripts, and the "install" in
/// `INSTALL - EHI.bat` must not be read as an install verb.
fn names_runnable_installer(original: &str, normalized: &str) -> bool
{
    let runs = ["run", "execute", "executar", "ejecutar"]
        .iter()
        .any(|word| has_line_token(LineNeedle { line: normalized, needle: word }));
    let lower = original.to_ascii_lowercase();
    let names_script = [".bat", ".cmd", ".ps1", ".sh"]
        .iter()
        .any(|extension| lower.contains(extension));
    return runs && names_script;
}

fn has_line_phrase(line: &str, phrase: &str) -> bool
{
    if phrase.is_empty()
    {
        return false;
    }
    if line == phrase || line.starts_with(&(phrase.to_string() + " "))
    {
        return true;
    }
    return line.contains(&format!(" {phrase} ")) || line.ends_with(&format!(" {phrase}"));
}

struct LinePath<'a>
{
    line: &'a str,
    path: &'a str,
}

fn add_readme_context_hints(text: &str, hints: &mut BTreeSet<String>)
{
    let lower = text.to_ascii_lowercase();
    if lower.contains("cleo")
    {
        hints.insert("readme mentions CLEO install requirements".to_string());
    }
    if lower.contains("modloader") || lower.contains("mod loader")
    {
        hints.insert("readme mentions Mod Loader install support".to_string());
    }
    if lower.contains("asi loader") || lower.contains(".asi")
    {
        hints.insert("readme mentions ASI/plugin install requirements".to_string());
    }
    if lower.contains("copy") && lower.contains("root")
    {
        hints.insert("readme mentions copying files to the game root".to_string());
    }
}

/// Parse a `.wrap` manifest before classification. Its entry is then removed
/// from the package content: the manifest is metadata, never a payload or
/// manual step, and a later export writes a fresh one.
fn collect_wrap_manifest_roots(report: &mut PackageReport) -> Result<(), AppError>
{
    let Some(manifest_path) = wrap_manifest_path(report) else {
        if matches!(report.kind, PackageKind::Wrap)
        {
            return Err(AppError::Usage(
                ".wrap package must contain wrap.json, manifest.json, or package.wrap.json"
                    .to_string(),
            ));
        }
        return Ok(());
    };
    let Some(text) =
        read_package_text_file(&report.package, &manifest_path, MANIFEST_README_MAX_BYTES)?
    else {
        return Ok(());
    };
    let manifest: WrapManifestFile = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid .wrap manifest {manifest_path}: {err}")))?;
    validate_wrap_manifest(report, &manifest_path, &manifest)?;
    if matches!(report.kind, PackageKind::Wrap)
    {
        // The manifest is the wrapper's own metadata, not mod content. Leaving
        // it in the entry list made it a manual placement step and made a
        // re-export refuse because the source already held a `wrap.json`.
        report.entries.retain(|entry| {
            entry.is_dir || !normalize_path(&entry.path).eq_ignore_ascii_case(&manifest_path)
        });
    }
    let roots = manifest
        .install_roots
        .into_iter()
        .map(manifest_install_root_from_json)
        .collect();
    report.manifest_roots = roots;
    if !report.manifest_roots.is_empty()
    {
        report
            .context_hints
            .insert(format!("using explicit .wrap manifest: {manifest_path}"));
    }
    return Ok(());
}

fn wrap_manifest_path(report: &PackageReport) -> Option<String>
{
    let known = ["wrap.json", "manifest.json", "package.wrap.json"];
    return report.entries.iter().find_map(|entry| {
        if entry.is_dir
        {
            return None;
        }
        let normalized = normalize_path(&entry.path);
        let lower = normalized.to_ascii_lowercase();
        if known
            .iter()
            .any(|name| lower == *name || lower.ends_with(&format!("/{name}")))
        {
            Some(normalized)
        }
        else
        {
            None
        }
    });
}

fn validate_wrap_manifest(
    report: &PackageReport,
    manifest_path: &str,
    manifest: &WrapManifestFile,
) -> Result<(), AppError>
{
    if manifest.install_roots.is_empty()
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} must define at least one install_roots entry"
        )));
    }
    for (idx, root) in manifest.install_roots.iter().enumerate()
    {
        validate_wrap_install_root(report, manifest_path, idx, root)?;
    }
    return Ok(());
}

fn validate_wrap_install_root(
    report: &PackageReport,
    manifest_path: &str,
    idx: usize,
    root: &WrapInstallRootFile,
) -> Result<(), AppError>
{
    let source = normalize_path(&root.source);
    let target = normalize_path(&root.target);
    validate_wrap_relative_path(WrapRelativePathField { manifest_path, idx, field: "source", value: &source })?;
    validate_wrap_relative_path(WrapRelativePathField { manifest_path, idx, field: "target", value: &target })?;
    validate_wrap_kind(manifest_path, idx, &root.kind)?;
    path_from_package_root(&target).map_err(|err| {
        AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].target is invalid: {err}"
        ))
    })?;
    if !has_wrap_source(report, &source)
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].source does not exist in package: {source}"
        )));
    }
    return Ok(());
}

struct WrapRelativePathField<'a>
{
    manifest_path: &'a str,
    idx: usize,
    field: &'a str,
    value: &'a str,
}

fn validate_wrap_relative_path(path_field: WrapRelativePathField<'_>) -> Result<(), AppError>
{
    let manifest_path = path_field.manifest_path;
    let idx = path_field.idx;
    let field = path_field.field;
    let value = path_field.value;
    if value.trim().is_empty()
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].{field} must not be empty"
        )));
    }
    let path = Path::new(value);
    if path.is_absolute() || value.starts_with('/') || has_parent_segment(value)
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].{field} must be a relative package path: {value}"
        )));
    }
    return Ok(());
}

fn has_parent_segment(value: &str) -> bool
{
    return value.split('/').any(|part| part == "..");
}

fn validate_wrap_kind(manifest_path: &str, idx: usize, kind: &str) -> Result<(), AppError>
{
    return if target_kind_from_manifest(kind).is_some()
    {
        Ok(())
    }
    else
    {
        Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].kind is unsupported: {kind}"
        )))
    };
}

fn has_wrap_source(report: &PackageReport, source: &str) -> bool
{
    if source == "."
    {
        return true;
    }
    return report.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path);
        path == source || path.starts_with(&format!("{source}/"))
    });
}

fn default_manifest_kind() -> String
{
    return "modloader".to_string();
}

#[derive(Deserialize)]
struct WrapManifestFile
{
    #[serde(default, alias = "install")]
    install_roots: Vec<WrapInstallRootFile>,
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

    let mut probes_left = if package_reads_are_in_process(&report.package)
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
            && document_declares_installation(&report.package, &entry.path)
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
    crate::planning::graphics_overlay::mark_graphics_overlay_root_files(&report.entries, &mut roots);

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

fn document_declares_installation(package: &Path, path: &str) -> bool
{
    let Ok(Some(head)) = read_package_text_file(package, path, README_PROBE_MAX_BYTES) else {
        return false;
    };
    let lower = head.to_ascii_lowercase();
    return lower.contains("installation")
        || lower.contains("how to install")
        || lower.contains("instructions");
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
        .map(|adapter| adapter.supports_add_on_delivery())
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

    let lower = path.to_ascii_lowercase();
    let gta_scripts = adapter
        .map(|adapter| adapter.has_scripts_folder())
        .unwrap_or(false);
    if gta_scripts && (lower == "scripts" || lower.starts_with("scripts/"))
    {
        // One scripts root, regardless of file type, so the whole folder lands in
        // scripts/ instead of being classified as ModLoader content.
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::Scripts);
        let mut notes = BTreeSet::new();
        notes.insert("GTA scripts load from the scripts/ folder".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root: "scripts".to_string(),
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
        .map(|adapter| adapter.mods_folder_is_mod_root())
        .unwrap_or(false);
    if saints_row && (lower == "mods" || lower.starts_with("mods/"))
    {
        // SR2's Juiced patch loads each Mods/<folder> as one mod; keep that root
        // so a package's Mods tree is preserved.
        let mut notes = BTreeSet::new();
        notes.insert("Saints Row mods load from Mods/<mod>".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root: mods_source_root(path),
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

/// `Mods/<mod>` for a path under the game's Mods folder, preserving case.
fn mods_source_root(path: &str) -> String
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() >= MIN_PATH_PARTS
    {
        return format!("{}/{}", parts[0], parts[1]);
    }
    return parts.first().copied().unwrap_or("Mods").to_string();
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
        let has_cleo_sibling = cleo_script_beside(entries, &lower, None);
        if covered.contains(&lower)
        {
            // A coarse folder candidate can own a config that belongs beside a
            // CLEO script elsewhere; move it out of the coarse root.
            if !has_cleo_sibling || !detach_config_from_coarse(roots, &lower, entry.size)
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
            Some(stem) => cleo_script_beside(entries, &lower, Some(stem)),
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
    // still sandboxes that content; only a pure runtime tree is global.
    let runtime_only = entries.iter().all(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return path
            .strip_prefix("modloader/")
            .and_then(|rest| rest.split('/').next())
            .is_none_or(|child| matches!(child, ".data" | ".profiles"));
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

/// Remove a config file from a coarse folder candidate so it can be placed
/// beside its CLEO script. Returns false when no coarse root owns it or it
/// already sits under its own parent.
fn detach_config_from_coarse(
    roots: &mut BTreeMap<String, InstallCandidate>,
    file_lower: &str,
    size: u64,
) -> bool
{
    let Some((parent, _)) = file_lower.rsplit_once('/') else
    {
        return false;
    };
    for candidate in roots.values_mut()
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
        return true;
    }
    return false;
}

/// Whether a CLEO script in this config's folder shares the given stem (or
/// any CLEO script when `stem` is None).
fn cleo_script_beside(entries: &[PackageEntry], file_lower: &str, stem: Option<&str>) -> bool
{
    let Some((folder, _)) = file_lower.rsplit_once('/') else
    {
        return false;
    };
    return entries.iter().filter(|entry| !entry.is_dir).any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return path.rsplit_once('/').is_some_and(|(other, name)| {
            other == folder
                && has_cleo_script_extension(name)
                && stem.is_none_or(|stem| plugin_stem(name) == Some(stem))
        });
    });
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

/// Strip quotes and punctuation from a word's edges so a quoted folder name
/// still matches: readmes write `"models"`, `'models'`, `(models)` and, in a
/// file decoded from a legacy codepage, `�models�`. Dots, dashes and
/// underscores stay: they are part of folder names such as `-Main` or
/// `v1.0.2`.
fn trim_name_edges(part: &str) -> &str
{
    return part.trim_matches(|character: char| {
        !(character.is_alphanumeric() || character == '_' || character == '-' || character == '.')
    });
}

fn list_folder_entries_inner(
    root: &Path,
    dir: &Path,
    entries: &mut Vec<PackageEntry>,
) -> Result<(), AppError>
{
    for entry in fs::read_dir(dir)?
    {
        let entry = entry?;
        let path = push_folder_entry(root, &entry, entries)?;
        let metadata = entry.metadata()?;
        if metadata.is_dir()
        {
            list_folder_entries_inner(root, &path, entries)?;
        }
    }
    return Ok(());
}

fn push_folder_entry(
    root: &Path,
    entry: &fs::DirEntry,
    entries: &mut Vec<PackageEntry>,
) -> Result<PathBuf, AppError>
{
    let path = entry.path();
    let metadata = entry.metadata()?;
    let package_entry = package_entry_from_folder(root, &path, &metadata);
    entries.push(package_entry);
    return Ok(path);
}

fn package_entry_from_folder(root: &Path, path: &Path, metadata: &fs::Metadata) -> PackageEntry
{
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let size = if metadata.is_file() {
        metadata.len()
    } else {
        0
    };
    return PackageEntry {
        path: rel,
        size,
        is_dir: metadata.is_dir(),
    };
}

#[cfg(test)]
mod tests
{
    include!("part_04_tests_01.rs");
    include!("part_04_tests_02.rs");

    #[test]
    fn the_7zip_listing_header_never_becomes_a_package_entry()
    {
        // `7z l -slt` first describes the archive itself (`Path = <the path
        // it was given>`), then prints `----------` before the entries. For
        // a package path given relative (run from the package's folder) that
        // header path is relative too and must not become a phantom file.
        let transcript = [
            "7-Zip 23.01 (x64)",
            "",
            "Listing archive: docs.7z",
            "",
            "--",
            "Path = docs.7z",
            "Type = 7z",
            "Physical Size = 9",
            "",
            "----------",
            "Path = readme.txt",
            "Size = 5",
            "Folder = -",
            "",
        ];
        let mut fields = crate::model::ArchiveEntryFields::default();
        let mut entries = Vec::new();
        for line in transcript
        {
            super::parse_archive_listing_line(line, &mut fields, &mut entries);
        }
        fields.flush_into(&mut entries);
        let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, vec!["readme.txt"]);
    }

    #[test]
    fn a_stale_readme_naming_an_absent_folder_is_not_applied()
    {
        let root = test_root("stale_readme_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("ehi.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Installation:\nExtract the folder \"EHI\" to your Modloader folder.\n",
                ),
                (
                    "Readme (original).txt",
                    "Installation:\nDrag all files from the \"GTA San Andreas\" folder to the root game folder.\n",
                ),
                ("EHI/CLEO/script.cs", "script"),
                ("EHI/map.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let stale = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("drag all files"))
            .expect("the stale sentence is recorded");
        assert!(
            stale.source.is_none() && stale.target.is_none(),
            "a folder from an older version is not borrowed from this package"
        );
        assert!(
            stale.confidence < crate::settings::readme_auto_confidence(),
            "the stale sentence is not auto-applied: {}",
            stale.confidence
        );
        let primary = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("extract the folder"))
            .expect("the current sentence is parsed");
        assert_eq!(primary.target.as_deref(), Some("modloader"));
        assert!(
            primary
                .source
                .as_deref()
                .is_some_and(|source| source.ends_with("EHI")),
            "the folder this package actually contains is the source: {:?}",
            primary.source
        );
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| {
                operation.source_root.ends_with("EHI")
                    && operation.target_root.starts_with(root.join("modloader"))
            }),
            "the author's ModLoader placement stands: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.ends_with("EHI")
                    || operation.target_root != root),
            "the stale root placement is not applied"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
}
