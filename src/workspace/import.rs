use crate::prelude::*;

const MAX_IMPORT_STAGING_COLLISIONS: usize = 1000;

/// The analysis and plan an import would use, produced without extracting or
/// writing anything.
pub(crate) struct PreparedImport
{
    pub(crate) report: PackageReport,
    pub(crate) plan: InstallPlan,
}

/// Preview the roots an import would plan, without touching the library, the
/// profile or the game. Uses the same analysis, refusals and plan builder as a
/// real import, so adopting it later (`--refresh-roots`) cannot surprise the
/// user with different destinations.
pub(crate) fn preview_import(
    package: &Path,
    options: &CommandOptions,
    include_all_options: bool,
) -> Result<(), AppError>
{
    let prepared = prepare_import(package, options, include_all_options)?;
    print_install_plan(&prepared.plan);
    print_root_drift(
        &prepared.plan,
        &prepared.report.option_groups,
        &options.game_root,
    );
    print_recovered_manual_steps(&prepared.report, &prepared.plan);
    println!(
        "dry run: nothing extracted or written; run `import \"{}\" --refresh-roots` to adopt these roots",
        package.display()
    );
    return Ok(());
}

/// Whether the previewed roots match the mod's stored config, and exactly how
/// they differ. An import with `--refresh-roots` is only meaningful when the
/// preview says something changed.
fn print_root_drift(plan: &InstallPlan, option_groups: &[String], game_root: &Path)
{
    if package_is_live_inside_game(game_root, &plan.package)
    {
        println!(
            "roots: the package is a live folder inside the game; a refresh can copy it into the library and duplicate the folder — review before adopting"
        );
        return;
    }
    let config_path = state_directory(game_root)
        .join("mods")
        .join(&plan.package_id)
        .join("mod.json");
    if !config_path.exists()
    {
        println!("roots: new package (no stored mod.json)");
        return;
    }
    let Ok(config) = read_mod_config_json(&config_path) else {
        println!("roots: stored mod.json could not be read; not compared");
        return;
    };
    let drift = root_drift(&stored_root_pairs(&config), &planned_root_pairs(plan, game_root));
    if drift.is_empty()
    {
        println!("roots: match the stored config");
        return;
    }
    println!("roots: differ from the stored config");
    for (source, target) in &drift.added
    {
        println!("  added: {source} -> {target}");
    }
    for (source, target) in &drift.removed
    {
        println!("  removed: {source} -> {target}");
    }
    for (source, old, new) in &drift.changed
    {
        println!("  changed: {source}: {old} => {new}");
    }
    if drift.removed.is_empty()
    {
        return;
    }
    let includes = suggested_includes(option_groups, &drift.removed);
    if includes.is_empty()
    {
        println!(
            "roots: the removals are a plan change, not a missing option; review them before refreshing"
        );
        return;
    }
    println!("roots: a refresh without the right selection would remove the roots above");
    for include in includes
    {
        println!("  keep it with: --include \"{include}\"");
    }
}

/// The option paths that would re-select the stored roots the preview skipped.
/// A stored root under an option needs that option included; the deepest
/// matching option is the smallest selection that keeps it.
fn suggested_includes(
    option_groups: &[String],
    removed: &[(String, String)],
) -> BTreeSet<String>
{
    let mut includes = BTreeSet::new();
    for (source, _) in removed
    {
        let source = source.to_ascii_lowercase();
        let mut best: Option<&String> = None;
        for option in option_groups
        {
            let option_lower = option.to_ascii_lowercase();
            let selects = source == option_lower
                || source.starts_with(&(option_lower.clone() + "/"));
            if !selects
            {
                continue;
            }
            let deeper = best
                .map(|current| option.matches('/').count() > current.matches('/').count())
                .unwrap_or(true);
            if deeper
            {
                best = Some(option);
            }
        }
        if let Some(option) = best
        {
            includes.insert(option.clone());
        }
    }
    return includes;
}

struct RootDrift
{
    added: Vec<(String, String)>,
    removed: Vec<(String, String)>,
    changed: Vec<(String, String, String)>,
}

impl RootDrift
{
    fn is_empty(&self) -> bool
    {
        return self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty();
    }
}

fn stored_root_pairs(config: &ModConfigJson) -> Vec<(String, String)>
{
    return config
        .install_roots
        .iter()
        .filter(|root| root.enabled)
        .map(|root| (root_key(&root.source), root_key(&root.target)))
        .collect();
}

fn planned_root_pairs(plan: &InstallPlan, game_root: &Path) -> Vec<(String, String)>
{
    return plan
        .operations
        .iter()
        .map(|operation| {
            let target = operation
                .target_root
                .strip_prefix(game_root)
                .map(|relative| relative.display().to_string())
                .unwrap_or_else(|_| operation.target_root.display().to_string());
            return (root_key(&operation.source_root), root_key(&target));
        })
        .collect();
}

/// Whether the package being previewed is a live folder inside the game (an
/// adopted mod) rather than an archive or library source.
fn package_is_live_inside_game(game_root: &Path, package: &Path) -> bool
{
    let root = game_root
        .display()
        .to_string()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let package = package
        .display()
        .to_string()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let root = root.trim_end_matches('/');
    return package == root || package.starts_with(&(root.to_string() + "/"));
}

fn root_key(path: &str) -> String
{
    let normalized = normalize_path(path).replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');
    if trimmed.is_empty()
    {
        return ".".to_string();
    }
    return trimmed.to_ascii_lowercase();
}

/// Pairwise drift by source: a source only on one side is added/removed; a
/// source on both sides with different targets is changed.
fn root_drift(stored: &[(String, String)], planned: &[(String, String)]) -> RootDrift
{
    let mut stored_by_source: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (source, target) in stored
    {
        stored_by_source
            .entry(source.as_str())
            .or_default()
            .insert(target.as_str());
    }
    let mut planned_by_source: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (source, target) in planned
    {
        planned_by_source
            .entry(source.as_str())
            .or_default()
            .insert(target.as_str());
    }
    let mut sources: BTreeSet<&str> = BTreeSet::new();
    sources.extend(stored_by_source.keys());
    sources.extend(planned_by_source.keys());
    let mut drift = RootDrift {
        added: Vec::new(),
        removed: Vec::new(),
        changed: Vec::new(),
    };
    for source in sources
    {
        let stored_targets: BTreeSet<&str> = stored_by_source
            .get(source)
            .cloned()
            .unwrap_or_default();
        let planned_targets: BTreeSet<&str> = planned_by_source
            .get(source)
            .cloned()
            .unwrap_or_default();
        if stored_targets.is_empty()
        {
            for target in planned_targets
            {
                drift.added.push((source.to_string(), target.to_string()));
            }
            continue;
        }
        if planned_targets.is_empty()
        {
            for target in stored_targets
            {
                drift.removed.push((source.to_string(), target.to_string()));
            }
            continue;
        }
        if stored_targets != planned_targets
        {
            drift.changed.push((
                source.to_string(),
                join_targets(&stored_targets),
                join_targets(&planned_targets),
            ));
        }
    }
    return drift;
}

fn join_targets(targets: &BTreeSet<&str>) -> String
{
    return targets.iter().copied().collect::<Vec<_>>().join(", ");
}

/// Analyze a package and build the plan a real import would persist. All
/// refusals (installer payload, OpenIV package, standalone tool, nothing to
/// install) happen here, so a preview and an import agree.
fn prepare_import(
    package: &Path,
    options: &CommandOptions,
    include_all_options: bool,
) -> Result<PreparedImport, AppError>
{
    ensure_gta_install(&options.game_root)?;
    let report = analyze_package(package, &options.game_root)?;
    if installer_payload(&report.entries)
    {
        return Err(AppError::Usage(format!(
            "{} is an executable installer payload, not a mod archive; run its installer manually and import the extracted mod folder instead",
            package.display()
        )));
    }
    if openiv_package(&report.entries)
    {
        return Err(AppError::Usage(format!(
            "{} is an OpenIV (.oiv) package with an assembly.xml; apply it in OpenIV instead of importing its content loose",
            package.display()
        )));
    }
    // A standalone tool (a downgrader, patcher or converter with its own
    // executable and libraries) is run from wherever it sits; it is not game
    // content. A bundled game executable is not a tool. Only a package with no
    // install rule and no detected option can be a tool: a real mod package
    // that also ships a helper executable still has a plan.
    let standalone_tool = if report.install_candidates.is_empty()
        && report.option_groups.is_empty()
    {
        standalone_tool(&report, &options.game_root)
    }
    else
    {
        None
    };
    // A package of documents alone (a download link, a readme pointing at the
    // real file) has nothing a profile could install; importing it would add an
    // empty mod to the library and hide that the payload was never downloaded.
    if let Some(tool) = standalone_tool
    {
        return Err(AppError::Usage(format!(
            "{} looks like a standalone tool (`{tool}`); run it directly and import the game content it produces instead",
            package.display()
        )));
    }
    let has_plan = !report.install_candidates.is_empty()
        || !report.manual_payloads.is_empty()
        || !report.option_groups.is_empty();
    if !has_plan
    {
        let file_count = report.entries.iter().filter(|entry| !entry.is_dir).count();
        return Err(AppError::Usage(format!(
            "{} has no installable content ({file_count} file(s), documentation only); download the real package or import the extracted mod folder instead",
            package.display()
        )));
    }
    let mut effective_options = options.clone();
    if include_all_options
    {
        let options_detected = detected_option_sources(&report);
        let count = options_detected.len();
        effective_options.includes.extend(options_detected);
        if count > 0
        {
            println!("included {count} detected option group(s)");
        }
    }
    // With no explicit selection, reproduce the option choice stored on the mod.
    super::mod_config::apply_stored_includes(&mut effective_options.includes, &options.game_root, package);
    let plan = build_install_plan(&report, &effective_options);
    return Ok(PreparedImport { report, plan });
}

/// Import a package, optionally selecting every detected option group. The
/// chosen roots are persisted in `mod.json`, so the option decision survives.
pub(crate) fn import_package_with_options(
    package: &Path,
    options: &CommandOptions,
    include_all_options: bool,
    refresh_roots: bool,
) -> Result<(), AppError>
{
    ensure_state(&options.game_root)?;
    let prepared = prepare_import(package, options, include_all_options)?;
    let report = prepared.report;
    let plan = prepared.plan;
    let package_id = plan.package_id.clone();
    let library_root = state_directory(&options.game_root)
        .join("library")
        .join(&package_id);
    let source_root = library_root.join("source");
    fs::create_dir_all(&library_root)?;

    let staged_source = stage_import_source(package, &library_root, &package_id)?;
    replace_import_source(&source_root, &staged_source, &package_id)?;

    write_import_manifest(package, &library_root, &report, &plan, &source_root)?;
    write_mod_config_json_with_source_mode(&report, &plan, Some(&source_root), refresh_roots)?;
    println!("imported: {package_id}");
    println!("source : {}", source_root.display());
    let manual_steps = manual_payloads_not_planned(&report, &plan).len() + recovered_manual_payloads(&report, &report.manual_payloads, &plan).len();
    if manual_steps > 0
    {
        println!(
            "manual steps: {manual_steps} file(s) need an external tool; see `mod info {package_id}`"
        );
    }
    return Ok(());
}

/// An OpenIV package: its `assembly.xml` describes archive edits OpenIV must
/// apply. Copying the content loose would install the wrong thing, so import
/// refuses and points at the right tool.
fn openiv_package(entries: &[PackageEntry]) -> bool
{
    return entries
        .iter()
        .any(|entry| !entry.is_dir && entry.path.eq_ignore_ascii_case("assembly.xml"));
}

/// A package whose only payload is an installer executable. Importing it would
/// copy the installer into the game instead of installing the mod; refuse and
/// require the user to run it and import the extracted result.
/// The package's root-level executable, when it is a standalone tool rather
/// than one of the target game's own executables.
fn standalone_tool(report: &PackageReport, game_root: &Path) -> Option<String>
{
    let game_executables: BTreeSet<String> = discover_install_at(game_root)
        .map(|install| {
            install
                .variants
                .iter()
                .flat_map(|variant| variant.executables.iter())
                .map(|name| name.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    return report.entries.iter().find_map(|entry| {
        if entry.is_dir
        {
            return None;
        }
        let path = normalize_path(&entry.path);
        let lower = path.to_ascii_lowercase();
        let is_root_executable = !path.contains('/') && lower.ends_with(".exe");
        if !is_root_executable || game_executables.contains(&lower)
        {
            return None;
        }
        return Some(path);
    });
}

fn installer_payload(entries: &[PackageEntry]) -> bool
{
    const INSTALLER: [&str; 5] = ["exe", "msi", "mmrc", "bat", "cmd"];
    const CONTENT: [&str; 38] = [
        "asi", "dll", "cs", "cs4", "cs3", "cleo", "dff", "txd", "col", "img", "rpf",
        "vpp_pc", "scm", "ifp", "ide", "ipl", "dat", "gxt", "wtd", "wdr", "wdd", "esp",
        "esm", "bsa", // audio, video and raw texture payloads are content too
        "wav", "ogg", "mp3", "flac", "aac", "opus", "wma", "bik", "avi", "mp4", "wmv",
        "mkv", "dds", "tga",
    ];
    let mut has_installer = false;
    let mut has_content = false;
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let extension = Path::new(&entry.path)
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        has_installer |= INSTALLER.contains(&extension.as_str());
        has_content |= CONTENT.contains(&extension.as_str());
    }
    return has_installer && !has_content;
}

fn stage_import_source(
    package: &Path,
    library_root: &Path,
    package_id: &str,
) -> Result<PathBuf, AppError>
{
    let staged_source = unique_import_staging_path(library_root, package_id);
    fs::create_dir_all(&staged_source)?;

    let import_result = if package.is_dir() {
        copy_tree_contents(package, &staged_source)
    } else {
        extract_archive_to_directory(package, &staged_source)
    };

    if let Err(err) = import_result
    {
        remove_directory_if_exists(&staged_source)?;
        return Err(err);
    }

    return Ok(staged_source);
}

fn unique_import_staging_path(library_root: &Path, package_id: &str) -> PathBuf
{
    let base = format!(".pending-source-{}-{}", safe_name(package_id), unix_now());
    for suffix in 0..MAX_IMPORT_STAGING_COLLISIONS
    {
        // literal: allow domain threshold is documented by the surrounding code
        let name = if suffix == 0 {
            base.clone()
        } else {
            format!("{base}-{suffix}")
        };
        let candidate = library_root.join(name);
        if !candidate.exists()
        {
            return candidate;
        }
    }
    return library_root.join(format!("{base}-fallback"));
}

fn replace_import_source(
    source_root: &Path,
    staged_source: &Path,
    package_id: &str,
) -> Result<(), AppError>
{
    let replaced_source = replacement_backup_path(source_root, package_id);
    if replaced_source.exists()
    {
        remove_directory_if_exists(&replaced_source)?;
    }

    let had_previous_source = source_root.exists();
    if had_previous_source
    {
        fs::rename(source_root, &replaced_source)?;
    }

    return match fs::rename(staged_source, source_root) {
        Ok(()) => {
            remove_directory_if_exists(&replaced_source)?;
            Ok(())
        }
        Err(err) => {
            let previous_source = PreviousSourceState::from_exists(had_previous_source);
            restore_previous_source(source_root, &replaced_source, previous_source)?;
            Err(AppError::Io(err))
        }
    };
}

fn replacement_backup_path(source_root: &Path, package_id: &str) -> PathBuf
{
    let parent = source_root.parent().unwrap_or_else(|| Path::new("."));
    return parent.join(format!(
        ".replaced-source-{}-{}",
        safe_name(package_id),
        unix_now()
    ));
}

enum PreviousSourceState
{
    Present,
    Absent,
}

impl PreviousSourceState
{
    fn from_exists(exists: bool) -> Self
    {
        return if exists { Self::Present } else { Self::Absent };
    }
}
fn restore_previous_source(
    source_root: &Path,
    replaced_source: &Path,
    previous_source: PreviousSourceState,
) -> Result<(), AppError>
{
    if source_root.exists()
    {
        remove_directory_if_exists(source_root)?;
    }
    if matches!(previous_source, PreviousSourceState::Present) && replaced_source.exists()
    {
        fs::rename(replaced_source, source_root)?;
    }
    return Ok(());
}

fn write_import_manifest(
    package: &Path,
    library_root: &Path,
    report: &PackageReport,
    plan: &InstallPlan,
    source_root: &Path,
) -> Result<(), AppError>
{
    fs::create_dir_all(library_root)?;
    let import_manifest = library_root.join("import.json");
    let tree = hash_tree(source_root)?;
    let archive_sha256 = if package.is_file()
    {
        Some(sha256_file(package)?)
    }
    else
    {
        None
    };
    let manifest = ImportManifest {
        version: 1,
        id: plan.package_id.clone(),
        package: package.display().to_string(),
        imported_unix: unix_now(),
        entry_count: report.entries.len(),
        operation_count: plan.operations.len(),
        archive_sha256,
        source_tree_sha256: Some(tree.tree_sha256),
        file_count: tree.files.len(),
        total_bytes: tree.total_bytes,
    };
    let mut text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Usage(format!("serialize import json: {err}")))?;
    text.push('\n');
    write_text_atomic(&import_manifest, &text)
        .with_context(|| format!("write import manifest {}", import_manifest.display()))?;
    return Ok(());
}

/// The `import.json` manifest recorded for each imported package. Serialized and
/// parsed with `serde_json` (like `mod.json`/`profile.json`) so the on-disk form
/// survives reformatting or minifying instead of relying on one-field-per-line
/// prefix matching.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct ImportManifest
{
    pub(crate) version: u32,
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) imported_unix: u64,
    pub(crate) entry_count: usize,
    pub(crate) operation_count: usize,
    /// SHA-256 of the original archive. `None` for folder imports.
    pub(crate) archive_sha256: Option<String>,
    /// Deterministic SHA-256 of the imported source tree.
    pub(crate) source_tree_sha256: Option<String>,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
}

/// Read an import manifest, tolerating any valid JSON layout (pretty, minified,
/// reordered) rather than a fixed line format.
pub(crate) fn read_import_manifest(path: &Path) -> Result<ImportManifest, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read import manifest {}", path.display()))?;
    let manifest: ImportManifest = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid import json {}: {err}", path.display())))?;
    if manifest.version > CURRENT_IMPORT_MANIFEST_VERSION
    {
        return Err(AppError::Usage(format!(
            "import manifest {} is version {}, newer than this manager supports (max {}); update sa-mod-manager",
            path.display(),
            manifest.version,
            CURRENT_IMPORT_MANIFEST_VERSION
        )));
    }
    return Ok(manifest);
}

/// Highest import-manifest format this manager writes/reads. Version 0 is a
/// legacy manifest that predates the field.
const CURRENT_IMPORT_MANIFEST_VERSION: u32 = 1;

pub(crate) fn target_template(kind: &TargetKind, package_id: &str) -> String
{
    return match kind {
        TargetKind::ModLoader => {
            format!(
                "modloader/{}",
                crate::settings::modloader_folder_name(package_id)
            )
        }
        TargetKind::Cleo => "CLEO".to_string(),
        TargetKind::CleoText => "CLEO/cleo_text".to_string(),
        TargetKind::CleoPlugin => "CLEO/cleo_plugins".to_string(),
        TargetKind::CleoModules => "CLEO/cleo_modules".to_string(),
        TargetKind::CleoSaves => "CLEO/cleo_saves".to_string(),
        TargetKind::Asi | TargetKind::Bootstrap => ".".to_string(),
        TargetKind::Scripts => "scripts".to_string(),
        TargetKind::DirectManaged => ".".to_string(),
    };
}

fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn openiv_assembly_is_recognized()
    {
        let entries = vec![
            PackageEntry {
                path: "assembly.xml".to_string(),
                size: 1,
                is_dir: false,
            },
            PackageEntry {
                path: "content/vehicle.wdr".to_string(),
                size: 1,
                is_dir: false,
            },
        ];
        assert!(openiv_package(&entries));
        assert!(!openiv_package(&[PackageEntry {
            path: "plugins/Mod.asi".to_string(),
            size: 1,
            is_dir: false,
        }]));
    }

    fn entry(path: &str) -> PackageEntry
    {
        return PackageEntry {
            path: path.to_string(),
            size: 1,
            is_dir: false,
        };
    }

    #[test]
    fn an_installer_must_lack_mod_content_including_media()
    {
        // A setup payload with nothing installable stays refused.
        assert!(installer_payload(&[
            entry("Setup.exe"),
            entry("license.txt"),
        ]));
        // A bundled game executable beside audio content is a mod package, not
        // an installer.
        assert!(!installer_payload(&[
            entry("to SA folder/gta_sa.exe"),
            entry("to modloader/Sounds/bank_001.wav"),
        ]));
        assert!(!installer_payload(&[
            entry("Setup.exe"),
            entry("data/vehicle.dds"),
        ]));
    }

    #[test]
    fn read_import_manifest_tolerates_minified_and_reordered_json()
    {
        let root = test_root("import_manifest_minified");
        // Minified, fields reordered, whitespace stripped â€” the old
        // one-field-per-line parser would have yielded zeros for all of these.
        let path = root.join("import.json");
        fs::write(
            &path,
            r#"{"operation_count":7,"id":"minified_mod","imported_unix":1234,"version":1,"entry_count":9,"package":"pkg.7z"}"#,
        )
        .expect("the test fixture is created before this assertion reads it");

        let manifest = read_import_manifest(&path)
            .expect("the test fixture is created before this assertion reads it");

        assert_eq!(manifest.id, "minified_mod");
        assert_eq!(manifest.imported_unix, 1234); // literal: allow test fixture value is the specimen under judgment
        assert_eq!(manifest.entry_count, 9); // literal: allow test fixture value is the specimen under judgment
        assert_eq!(manifest.operation_count, 7); // literal: allow test fixture value is the specimen under judgment
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn replace_import_source_removes_stale_files()
    {
        let root = test_root("replace_removes_stale");
        let source = root.join("source");
        let staged = root.join(".pending-source-test");
        fs::create_dir_all(&source)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&staged)
            .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("old_only.txt"), "old")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("shared.txt"), "old")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(staged.join("shared.txt"), "new")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(staged.join("new_only.txt"), "new")
            .expect("the test fixture is created before this assertion reads it");

        replace_import_source(&source, &staged, "test_mod")
            .expect("the test fixture is created before this assertion reads it");

        assert!(!source.join("old_only.txt").exists());
        assert_eq!(
            fs::read_to_string(source.join("shared.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "new"
        );
        assert_eq!(
            fs::read_to_string(source.join("new_only.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "new"
        );
        assert!(!staged.exists());
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn replace_import_source_restores_old_source_when_new_source_cannot_move()
    {
        let root = test_root("replace_restores_old");
        let source = root.join("source");
        let staged = root.join(".missing-pending-source-test");
        fs::create_dir_all(&source)
            .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("existing.txt"), "old")
            .expect("the test fixture is created before this assertion reads it");

        let result = replace_import_source(&source, &staged, "test_mod");

        assert!(result.is_err());
        assert_eq!(
            fs::read_to_string(source.join("existing.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "old"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn installer_only_payload_is_refused_but_installer_plus_mod_content_is_not()
    {
        let entry = |path: &str| PackageEntry {
            path: path.to_string(),
            size: 0,
            is_dir: false,
        };
        assert!(installer_payload(&[
            entry("10034-dyrki-ot-pul.exe"),
            entry("10034-dyrki-ot-pul.mmrc"),
        ]));
        assert!(!installer_payload(&[
            entry("setup.exe"),
            entry("Readme (or die).txt"),
            entry("mod/CLEO/script.cs"),
        ]));
        assert!(!installer_payload(&[entry("modloader/Example/a.dff")]));
    }

    #[test]
    fn selecting_a_language_container_includes_its_children()
    {
        let root = test_root("language_container");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("EN").join("Improved Streaming")).expect("create fixture");
        fs::create_dir_all(source.join("PT").join("Improved Streaming")).expect("create fixture");
        fs::write(
            source.join("EN").join("Improved Streaming").join("stream.asi"),
            b"asi",
        )
        .expect("write fixture");
        fs::write(
            source.join("PT").join("Improved Streaming").join("stream.asi"),
            b"asi",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.is_empty(),
            "no language is selected by default: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        let mut english = options.clone();
        english.includes.insert("EN".to_string());
        let plan = build_install_plan(&report, &english);
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root.contains("EN")),
            "selecting the container selects its child: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("PT")),
            "the other language stays unselected"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_named_folder_root_collapses_its_own_split_operation()
    {
        let root = test_root("folder_root_split");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("Main").join("CLEO")).expect("create fixture");
        fs::write(source.join("Main").join("model.dff"), b"model").expect("write fixture");
        fs::write(source.join("Main").join("CLEO").join("script.cs"), b"script")
            .expect("write fixture");
        fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the folder \"Main\" to your Modloader folder.\n",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert_eq!(
            plan.operations.len(),
            1,
            "the author's folder is one root: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert_eq!(plan.operations[0].source_root, "Main");
        assert!(
            plan.operations[0]
                .target_root
                .starts_with(game_root.join("modloader")),
            "the folder goes to ModLoader as the readme says"
        );
        assert_eq!(plan.operations[0].file_count, 2);
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_live_package_inside_the_game_is_recognized()
    {
        let root = Path::new("F:/Games/SA");
        assert!(package_is_live_inside_game(
            root,
            Path::new("F:/Games/SA/modloader/SkyGfx")
        ));
        assert!(package_is_live_inside_game(
            root,
            Path::new(r"F:\Games\SA\modloader\SkyGfx")
        ));
        assert!(!package_is_live_inside_game(
            root,
            Path::new("E:/Mods/GTa Sa/SkyGfx.7z")
        ));
        assert!(!package_is_live_inside_game(
            root,
            Path::new("F:/Games/SA2/Mod")
        ));
    }

    #[test]
    fn a_removed_stored_root_suggests_the_option_that_keeps_it()
    {
        let options = vec![
            "EN".to_string(),
            "EN/(settings)".to_string(),
            "PT".to_string(),
        ];
        let removed = vec![(
            "en/pedskills".to_string(),
            "modloader/pedskills".to_string(),
        )];
        assert_eq!(
            suggested_includes(&options, &removed),
            BTreeSet::from(["EN".to_string()]),
            "the shallow option is enough for a child root"
        );
        let deep = vec![(
            "en/(settings)/(hard, mod default)".to_string(),
            "x".to_string(),
        )];
        assert_eq!(
            suggested_includes(&options, &deep),
            BTreeSet::from(["EN/(settings)".to_string()]),
            "the deepest selecting option is the smallest selection"
        );
        let plan_change = vec![(
            ".".to_string(),
            "modloader/water fix".to_string(),
        )];
        assert!(
            suggested_includes(&options, &plan_change).is_empty(),
            "a root outside every option is a plan change, not a missing selection"
        );
    }

    #[test]
    fn selecting_a_language_does_not_select_nested_settings_variants()
    {
        let root = test_root("nested_settings_options");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("EN").join("PedSkills")).expect("create fixture");
        fs::create_dir_all(source.join("EN").join("(settings)").join("hard"))
            .expect("create fixture");
        fs::create_dir_all(source.join("EN").join("(settings)").join("soft"))
            .expect("create fixture");
        fs::write(source.join("EN").join("PedSkills").join("pedskills.asi"), b"asi")
            .expect("write fixture");
        fs::write(
            source.join("EN").join("(settings)").join("hard").join("pedskills.ini"),
            b"hard",
        )
        .expect("write fixture");
        fs::write(
            source.join("EN").join("(settings)").join("soft").join("pedskills.ini"),
            b"soft",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let mut options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        options.includes.insert("EN".to_string());
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| {
                operation.source_root.contains("PedSkills")
            }),
            "the language selection installs the payload: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("(settings)")),
            "nested settings choices stay unselected: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_language_wrapper_around_the_named_folder_is_absorbed()
    {
        let root = test_root("language_wrapper_folder");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("EN").join("Real Skybox").join("realskybox"))
            .expect("create fixture");
        fs::write(
            source.join("EN").join("Real Skybox").join("realskybox").join("a.dff"),
            b"model",
        )
        .expect("write fixture");
        fs::write(
            source.join("EN").join("Real Skybox").join("realskybox").join("b.txd"),
            b"tex",
        )
        .expect("write fixture");
        fs::write(source.join("EN").join("Real Skybox").join("real.asi"), b"asi")
            .expect("write fixture");
        fs::write(
            source.join("EN").join("Readme.txt"),
            "Installation:\nExtract the folder \"Real Skybox\" to your Modloader folder.\n",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let mut options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        options.includes.insert("EN".to_string());
        let plan = build_install_plan(&report, &options);
        assert_eq!(
            plan.operations.len(),
            1,
            "the author's folder absorbs the wrapper's files: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert_eq!(plan.operations[0].source_root, "EN/Real Skybox");
        assert!(
            plan.operations[0]
                .target_root
                .starts_with(game_root.join("modloader")),
            "the folder goes to ModLoader"
        );
        assert_eq!(plan.operations[0].file_count, 3);
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_multi_loader_sentence_installs_each_loader_tree_whole()
    {
        let root = test_root("multi_loader_roots");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("CLEO").join("Urbanize").join("CS")).expect("create fixture");
        fs::create_dir_all(source.join("modloader").join("Urbanize")).expect("create fixture");
        fs::write(
            source.join("CLEO").join("Urbanize").join("CS").join("a.cs"),
            b"script",
        )
        .expect("write fixture");
        fs::write(
            source.join("modloader").join("Urbanize").join("b.dat"),
            b"data",
        )
        .expect("write fixture");
        fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the \"CLEO\" and \"modloader\" folders to your GTA SA folder.\n",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let sources = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            sources,
            vec!["CLEO", "modloader"],
            "each loader folder is one whole root: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations[0].target_root.ends_with("CLEO"),
            "the CLEO tree stays under CLEO/"
        );
        assert!(
            plan.operations[1]
                .target_root
                .starts_with(game_root.join("modloader")),
            "the modloader tree stays under modloader/"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_quoted_alternative_keeps_the_option_grouping()
    {
        let root = test_root("quoted_alternative_options");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("Waxed")).expect("create fixture");
        fs::create_dir_all(source.join("Pubic")).expect("create fixture");
        fs::write(source.join("Waxed").join("same.txd"), b"waxed").expect("write fixture");
        fs::write(source.join("Pubic").join("same.txd"), b"pubic").expect("write fixture");
        fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the \"Waxed\" or \"Pubic\" folder to your Modloader folder.\n",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        assert!(
            report.option_groups.iter().any(|option| option == "Waxed"),
            "\"or\" alternatives stay options: {:?}",
            report.option_groups
        );
        assert!(
            report.option_groups.iter().any(|option| option == "Pubic"),
            "\"or\" alternatives stay options: {:?}",
            report.option_groups
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_settings_variant_mirrors_the_loader_tree_and_applies_last()
    {
        let root = test_root("settings_variant_mirror");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("CLEO").join("Urbanize")).expect("create fixture");
        fs::create_dir_all(
            source
                .join("(settings)")
                .join("2- Medium (default)")
                .join("CLEO")
                .join("Urbanize"),
        )
        .expect("create fixture");
        fs::write(
            source.join("CLEO").join("Urbanize").join("Urbanize.ini"),
            b"base",
        )
        .expect("write fixture");
        fs::write(
            source.join("CLEO").join("Urbanize").join("Urbanize.cs"),
            b"script",
        )
        .expect("write fixture");
        fs::write(
            source
                .join("(settings)")
                .join("2- Medium (default)")
                .join("CLEO")
                .join("Urbanize")
                .join("Urbanize.ini"),
            b"medium",
        )
        .expect("write fixture");
        fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the \"CLEO\" folder to your GTA SA folder.\n",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let mut options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        options
            .includes
            .insert("(settings)/2- Medium (default)".to_string());
        let plan = build_install_plan(&report, &options);
        let base = plan
            .operations
            .iter()
            .position(|operation| operation.source_root == "CLEO")
            .expect("the CLEO tree installs");
        let variant = plan
            .operations
            .iter()
            .position(|operation| {
                operation.source_root.ends_with("/CLEO")
                    && operation.source_root.contains("(settings)")
            })
            .expect("the settings variant installs");
        assert!(
            base < variant,
            "the variant copies after the base so its ini wins: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations[variant]
                .target_root
                .ends_with("CLEO"),
            "the mirrored tree keeps the CLEO target"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
        return root;
    }

    #[test]
    fn a_preview_plans_roots_without_creating_state()
    {
        let root = test_root("import_preview");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("-Main")).expect("create fixture");
        fs::write(source.join("Installation.txt"), "Installation:\nENG:\n-Copy the contents the \"-Main\" in your GTA San Andreas\n")
            .expect("write fixture");
        fs::write(source.join("-Main").join("enbseries.asi"), b"asi").expect("write fixture");
        fs::write(source.join("-Main").join("enbseries.ini"), b"[GLOBAL]\n").expect("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let prepared = prepare_import(&source, &options, false).expect("preview plan");
        assert_eq!(prepared.plan.operations.len(), 1);
        assert!(prepared.plan.operations[0].source_root.ends_with("-Main"));
        assert_eq!(prepared.plan.operations[0].target_root, game_root);
        assert!(
            !state_directory(&game_root).exists(),
            "a preview writes no library, profile or state"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
    #[test]
    fn root_drift_reports_added_removed_and_changed_sources()
    {
        let stored = vec![
            ("models".to_string(), "data".to_string()),
            ("old".to_string(), "modloader".to_string()),
        ];
        let planned = vec![
            ("models".to_string(), "models".to_string()),
            ("new".to_string(), ".".to_string()),
        ];
        let drift = root_drift(&stored, &planned);
        assert!(!drift.is_empty());
        assert_eq!(
            drift.changed,
            vec![("models".to_string(), "data".to_string(), "models".to_string())]
        );
        assert_eq!(drift.removed, vec![("old".to_string(), "modloader".to_string())]);
        assert_eq!(drift.added, vec![("new".to_string(), ".".to_string())]);
    }

    #[test]
    fn identical_roots_have_no_drift()
    {
        let roots = vec![("models".to_string(), "models".to_string())];
        assert!(root_drift(&roots, &roots).is_empty());
        assert_eq!(root_key(""), ".");
        assert_eq!(root_key("ModLoader\\"), "modloader");
    }

    #[test]
    fn a_translation_container_splits_into_per_language_roots()
    {
        let root = test_root("translation_split");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        for folder in ["(translation)/(en - default)", "(translation)/(pt-br)", "Main"]
        {
            fs::create_dir_all(source.join(folder)).expect("create fixture");
        }
        fs::write(source.join("(translation)/(en - default)/text.fxt"), b"EN").expect("write fixture");
        fs::write(source.join("(translation)/(pt-br)/text.fxt"), b"PT").expect("write fixture");
        fs::write(source.join("Main/thing.dff"), b"model").expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with("(en - default)")),
            "the English language folder is an option: {:?}",
            report.option_groups
        );
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with("(pt-br)"))
        );
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("translation")),
            "translations are skipped unless selected"
        );
        let mut selected = options.clone();
        selected
            .includes
            .insert("(translation)/(en - default)".to_string());
        let plan = build_install_plan(&report, &selected);
        let chosen = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.contains("en - default"))
            .expect("the selected language installs");
        assert_eq!(
            chosen.target_root,
            game_root.join("CLEO").join("cleo_text"),
            "language text lands flat in cleo_text"
        );
        assert_eq!(chosen.file_count, 1);
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_selected_overlay_applies_after_the_pack_it_overlays()
    {
        let root = test_root("overlay_order");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("Base")).expect("create fixture");
        fs::create_dir_all(source.join("Alt")).expect("create fixture");
        for file in ["a.txd", "b.txd", "c.txd"]
        {
            fs::write(source.join("Base").join(file), b"base").expect("write fixture");
        }
        for file in ["a.txd", "d.txd"]
        {
            fs::write(source.join("Alt").join(file), b"alt").expect("write fixture");
        }
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let mut options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        options.includes.insert("Base".to_string());
        options.includes.insert("Alt".to_string());
        let plan = build_install_plan(&report, &options);
        let position = |source: &str| {
            return plan
                .operations
                .iter()
                .position(|operation| operation.source_root.eq_ignore_ascii_case(source))
                .unwrap_or_else(|| panic!("no operation for {source}"));
        };
        assert!(
            position("Base") < position("Alt"),
            "the chosen overlay must copy after the base so its shared file wins: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
}
