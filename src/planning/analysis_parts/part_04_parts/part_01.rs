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

const MAX_QUALIFIER_WORDS: usize = 3;
/// "main <qualifier> folder/directory" names the game root when the qualifier
/// is a short game-title phrase ("main GTA V folder", "main game directory").
/// A qualifier naming a game subfolder ("main mods folder") keeps its own
/// meaning, so it is not treated as the root.
fn has_main_qualifier_folder_mention(line: &str) -> bool
{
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

fn has_game_asset_folder_mention(mention: GameAssetFolderMention<'_>) -> bool
{
    let line = mention.line;
    let folder = mention.folder;
    return has_line_token(LineNeedle { line, needle: folder })
        && (line.contains("folder") || line.contains("directory") || line.contains("copy"));
}

#[derive(Clone, Copy)]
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

fn has_named_file_in_folder(folder: &str, files: &[String]) -> bool
{
    let prefix = format!("{}/", folder.to_ascii_lowercase());
    return files
        .iter()
        .any(|path| path.to_ascii_lowercase().starts_with(&prefix));
}

fn has_name_mention(line: &str, name: &str) -> bool
{
    let words = name_words(&name.to_ascii_lowercase());
    return !words.is_empty() && has_line_token(LineNeedle { line, needle: &words });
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
    let names_file = has_extension && has_file_stem_mention(line_lower, &file_stem(path_lower));
    let names_folder = has_folder_containing_name(line_lower, path_lower);
    if !names_file && !names_folder
    {
        return None;
    }
    return Some(names_file);
}

const MIN_EVIDENCE_STEM_CHARS: usize = 5;
/// Whether the line names the stem as a whole word. Short stems are ordinary
/// words (`wad`, `hud`) and match prose too readily.
fn has_file_stem_mention(line_lower: &str, stem: &str) -> bool
{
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

/// Whether the line actually moves content into an archive. A step header
/// ("Open weapons.img located in …") names one but does not copy into it; only
/// a transfer verb makes a claim.
fn has_archive_content_claim(line_lower: &str) -> bool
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
fn has_runnable_installer_name(original: &str, normalized: &str) -> bool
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
    let parsed = serde_json::from_str::<WrapManifestFile>(&text);
    // Outside a .wrap package, `manifest.json` is as often another tool's
    // metadata (a Thunderstore package's, for one). One that declares no
    // install roots is not a .wrap manifest and stays package content; a
    // .wrap package must carry a valid one.
    let declares_roots = parsed
        .as_ref()
        .is_ok_and(|manifest| !manifest.install_roots.is_empty());
    if !matches!(report.kind, PackageKind::Wrap) && !declares_roots
    {
        return Ok(());
    }
    let manifest = parsed
        .map_err(|err| AppError::Usage(format!("invalid .wrap manifest {manifest_path}: {err}")))?;
    validate_wrap_manifest(report, &manifest_path, &manifest)?;
    refuse_content_for_another_game(manifest.game.as_deref(), &report.game_root, ".wrap package")?;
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
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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
