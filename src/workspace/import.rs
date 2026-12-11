use crate::prelude::*;
use super::content_identity::sha256_bytes;

/// Whether an import includes every detected option group or honours the
/// profile's stored choices.
#[derive(Clone, Copy)]
pub(crate) enum OptionSelection
{
    IncludeAll,
    DeclaredOnly,
}

impl OptionSelection
{
    pub(crate) fn includes_all(self) -> bool
    {
        return matches!(self, OptionSelection::IncludeAll);
    }
}

/// Whether an import refreshes the profile's install roots from the package.
#[derive(Clone, Copy)]
pub(crate) enum RootRefresh
{
    Refresh,
    Keep,
}

impl RootRefresh
{
    pub(crate) fn refreshes(self) -> bool
    {
        return matches!(self, RootRefresh::Refresh);
    }
}

/// Whether the caller already captured the pre-import rollback version.
#[derive(Clone, Copy)]
enum CaptureMode
{
    PreImport,
    AlreadyCaptured,
}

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
    include_all_options: OptionSelection,
    as_id: Option<&str>,
) -> Result<(), AppError>
{
    // The plan the import would write: under `--as-id`, that id's ModLoader
    // folder and its stored option choices.
    let prepared = prepare_import_with_id(package, options, include_all_options, as_id)?;
    let live = super::live_package::package_is_live_inside_game(
        &options.game_root,
        &prepared.plan.package,
    );
    if live
    {
        crate::progressln!(
            "note: this is a live folder; the fresh analysis below is not applied automatically"
        );
    }
    print_install_plan(&prepared.plan);
    super::live_package::print_root_drift(
        &prepared.plan,
        &prepared.report.option_groups,
        &options.game_root,
    );
    print_recovered_manual_steps(&prepared.report, &prepared.plan);
    if live
    {
        crate::progressln!(
            "dry run: nothing extracted or written; this is a live folder, so a run deploys it in place and import never copies it"
        );
        return Ok(());
    }
    crate::progressln!(
        "dry run: nothing extracted or written; run `import \"{}\" --refresh-roots` to adopt these roots",
        package.display()
    );
    return Ok(());
}

#[cfg(test)]
fn prepare_import(
    package: &Path,
    options: &CommandOptions,
    include_all_options: OptionSelection,
) -> Result<PreparedImport, AppError>
{
    return prepare_import_with_id(package, options, include_all_options, None);
}

/// Analyze a package and build the plan a real import would persist. All
/// refusals (installer payload, OpenIV package, standalone tool, nothing to
/// install) happen here, so a preview and an import agree.
fn prepare_import_with_id(
    package: &Path,
    options: &CommandOptions,
    include_all_options: OptionSelection,
    id_override: Option<&str>,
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
    if include_all_options.includes_all()
    {
        let options_detected = detected_option_sources(&report);
        let count = options_detected.len();
        effective_options.includes.extend(options_detected);
        if count > 0
        {
            crate::progressln!("included {count} detected option group(s)");
        }
    }
    // With no explicit selection, reproduce the option choice stored on the mod.
    // Keyed like the plan's id below: the `--as` id, else the package's name.
    let mod_id = id_override.map(safe_name).unwrap_or_else(|| package_id(package));
    super::mod_config::apply_stored_includes(&mut effective_options.includes, &options.game_root, &mod_id);
    let plan = build_install_plan_with_id(&report, &effective_options, id_override);
    return Ok(PreparedImport { report, plan });
}

/// A verified package identity and the exact plan a typed import operation
/// would execute.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImportOperationPreview
{
    pub(crate) package_id: String,
    pub(crate) package_identity: String,
    pub(crate) plan_digest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) dependencies: Vec<String>,
    pub(crate) operations: Vec<ImportOperationSummary>,
    pub(crate) included_options: Vec<String>,
    pub(crate) skipped_options: Vec<String>,
    pub(crate) warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImportOperationSummary
{
    pub(crate) source_root: String,
    pub(crate) target_kind: String,
    pub(crate) target_root: String,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
    pub(crate) optional: bool,
}

fn package_identity(package: &Path) -> Result<String, AppError>
{
    return if package.is_dir()
    {
        hash_tree(package).map(|tree| tree.tree_sha256)
    }
    else
    {
        sha256_file(package)
    };
}

/// The options an operation's plan is built with: no explicit selection, so
/// the mod's stored option choices apply, as in the preview that authorizes it.
fn operation_plan_options(game_root: &Path) -> CommandOptions
{
    return CommandOptions {
        game_root: game_root.to_path_buf(),
        profile: String::new(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
}

/// The plan an authorized deploy operation executes: built exactly as the
/// preview that authorized it, and refused before anything is written unless
/// it is the plan whose digest was authorized.
pub(crate) fn authorized_operation_plan(
    package: &Path,
    game_root: &Path,
    include_all_options: OptionSelection,
    authorized_digest: &str,
) -> Result<PreparedImport, AppError>
{
    let prepared = prepare_import_with_id(
        package,
        &operation_plan_options(game_root),
        include_all_options,
        None,
    )?;
    let digest = import_plan_digest(&package_identity(package)?, &prepared.plan)?;
    if digest != authorized_digest
    {
        return Err(AppError::Usage(format!(
            "the plan for {} is no longer the one this operation authorized; propose the deployment again",
            package.display()
        )));
    }
    return Ok(prepared);
}

fn import_plan_digest(
    package_identity: &str,
    plan: &InstallPlan,
) -> Result<String, AppError>
{
    let mut operations = plan
        .operations
        .iter()
        .map(|operation| {
            serde_json::json!({
                "source_root": operation.source_root,
                "target_kind": operation.target_kind.to_string(),
                "target_root": operation.target_root.display().to_string(),
                "file_count": operation.file_count,
                "total_bytes": operation.total_bytes,
                "optional": operation.optional,
            })
        })
        .collect::<Vec<_>>();
    operations.sort_by_key(|value| value.to_string());
    let canonical = serde_json::json!({
        "package_id": plan.package_id,
        "package_identity": package_identity,
        "operations": operations,
        "included_options": plan.included_options,
        "skipped_options": plan.skipped_options,
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize import plan digest: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}

/// Analyze a package without extracting it and return the identity and plan a
/// typed import operation will bind. The same analysis and refusals are used by
/// real imports.
pub(crate) fn preview_import_operation(
    package: &Path,
    game_root: &Path,
    include_all_options: OptionSelection,
    as_id: Option<&str>,
) -> Result<ImportOperationPreview, AppError>
{
    let prepared = prepare_import_with_id(
        package,
        &operation_plan_options(game_root),
        include_all_options,
        as_id,
    )?;
    let package_identity = package_identity(package)?;
    let plan_digest = import_plan_digest(&package_identity, &prepared.plan)?;
    let operations = prepared
        .plan
        .operations
        .iter()
        .map(|operation| ImportOperationSummary {
            source_root: operation.source_root.clone(),
            target_kind: operation.target_kind.to_string(),
            target_root: operation.target_root.display().to_string(),
            file_count: operation.file_count,
            total_bytes: operation.total_bytes,
            optional: operation.optional,
        })
        .collect();
    let metadata = prepared.report.package_metadata.first();
    let dependencies = prepared
        .report
        .package_metadata
        .iter()
        .flat_map(|metadata| metadata.dependencies.iter())
        .map(|dependency| {
            format!(
                "{} {}{}",
                dependency.kind,
                dependency.id,
                dependency
                    .version
                    .as_deref()
                    .map(|version| format!(" {version}"))
                    .unwrap_or_default()
            )
        })
        .collect::<Vec<_>>();
    return Ok(ImportOperationPreview {
        package_id: prepared.plan.package_id.clone(),
        package_identity,
        plan_digest,
        display_name: metadata.and_then(|metadata| metadata.name.clone()),
        version: metadata.and_then(|metadata| metadata.version.clone()),
        dependencies,
        operations,
        included_options: prepared.plan.included_options.clone(),
        skipped_options: prepared.plan.skipped_options.clone(),
        warnings: prepared.plan.warnings.clone(),
    });
}

/// Import a package, optionally selecting every detected option group. The
/// chosen roots are persisted in `mod.json`, so the option decision survives.
pub(crate) fn import_package_with_options(
    package: &Path,
    options: &CommandOptions,
    include_all_options: OptionSelection,
    refresh_roots: RootRefresh,
) -> Result<(), AppError>
{
    return import_package_with_options_as(ImportRequest {
        package,
        options,
        include_all_options: include_all_options.includes_all(),
        refresh_roots: refresh_roots.refreshes(),
        as_id: None,
    });
}

/// One import: the package, the command options it runs under, how option
/// groups and install roots are treated, and an optional explicit mod id.
pub(crate) struct ImportRequest<'a>
{
    pub(crate) package: &'a Path,
    pub(crate) options: &'a CommandOptions,
    pub(crate) include_all_options: bool,
    pub(crate) refresh_roots: bool,
    /// An update of an existing mod reuses its id even when the new release
    /// archive has a different name.
    pub(crate) as_id: Option<&'a str>,
}

/// Import with an explicit mod id: an update of an existing mod reuses its id
/// even when the new release archive has a different name.
pub(crate) fn import_package_with_options_as(
    request: ImportRequest<'_>,
) -> Result<(), AppError>
{
    return import_package_with_options_as_inner(request, CaptureMode::PreImport);
}

/// Import for a caller that already captured (and durably recorded) the
/// pre-import version. The source swap then cannot happen before the rollback
/// identity is on disk.
pub(crate) fn import_package_with_options_as_preserving_capture(
    request: ImportRequest<'_>,
) -> Result<(), AppError>
{
    return import_package_with_options_as_inner(request, CaptureMode::AlreadyCaptured);
}

/// Refuse an import whose derived id already belongs to a differently named
/// package. Ids are `safe_name` of the package name, which is lossy: every
/// fully non-ASCII name becomes `unnamed`, and `Cars v2` and `Guns v2` both end
/// in `v2`. Importing under an existing id is an update of that mod (its
/// library source is swapped and its mod.json merged), so a second, unrelated
/// package would silently replace the first and inherit its settings. An
/// explicit `--as` id skips this check: the caller has said which mod it is.
fn refuse_foreign_id_takeover(
    game_root: &Path,
    package: &Path,
    package_id: &str,
) -> Result<(), AppError>
{
    let config_path = state_directory(game_root)
        .join("mods")
        .join(package_id)
        .join("mod.json");
    let Ok(existing) = read_mod_config_json(&config_path) else {
        return Ok(());
    };
    if package_identity_name(&existing.package) == package_identity_name(package)
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "mod id `{package_id}` already belongs to {}, and {} is a different package; import it under its own id with --as <id>, or pass --as {package_id} if it is an update of that mod",
        existing.package.display(),
        package.display()
    )));
}

/// A package's name for identity: an archive loses its archive extension, a
/// folder keeps every dot (`HD.Weapons` is not `HD.Vehicles`). Case and runs
/// of separators are ignored, so `My Mod.zip` and `my_mod.zip` are one package,
/// while non-ASCII letters are kept, so two Cyrillic names stay distinct.
fn package_identity_name(path: &Path) -> String
{
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let is_archive = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "zip" | "7z" | "rar" | "wrap"
            )
        })
        .unwrap_or(false);
    let name = if is_archive
    {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or(file_name)
    }
    else
    {
        file_name
    };
    let mut identity = String::new();
    let mut separator = false;
    for ch in name.chars().flat_map(char::to_lowercase)
    {
        if ch.is_alphanumeric()
        {
            if separator && !identity.is_empty()
            {
                identity.push('_');
            }
            separator = false;
            identity.push(ch);
        }
        else
        {
            separator = true;
        }
    }
    return identity;
}

fn import_package_with_options_as_inner(
    request: ImportRequest<'_>,
    capture_pre_import: CaptureMode,
) -> Result<(), AppError>
{
    let capture_pre_import = matches!(capture_pre_import, CaptureMode::PreImport);
    let ImportRequest {
        package,
        options,
        include_all_options,
        refresh_roots,
        as_id,
    } = request;
    ensure_state(&options.game_root)?;
    let option_selection = if include_all_options
    {
        OptionSelection::IncludeAll
    }
    else
    {
        OptionSelection::DeclaredOnly
    };
    let prepared = prepare_import_with_id(package, options, option_selection, as_id)?;
    let report = prepared.report;
    let plan = prepared.plan;
    let package_id = plan.package_id.clone();
    super::live_package::refuse_live_reimport(&options.game_root, package, &package_id)?;
    if as_id.is_none()
    {
        refuse_foreign_id_takeover(&options.game_root, package, &package_id)?;
    }
    let library_root = state_directory(&options.game_root)
        .join("library")
        .join(&package_id);
    let source_root = library_root.join("source");
    fs::create_dir_all(&library_root)?;

    let staged_source = stage_import_source(package, &library_root, &package_id)?;
    if matches!(report.kind, PackageKind::Wrap)
    {
        super::wrap::strip_wrap_manifest(&staged_source)?;
    }
    // Keep the version being replaced as a rollback point before the source
    // swap makes it unrecoverable. Update batches capture (and persist the key)
    // themselves, so they pass `capture_pre_import = false`.
    if capture_pre_import && source_root.is_dir()
    {
        super::update_history::capture_current_version(
            &options.game_root,
            &package_id,
            "pre-import",
        )?;
    }
    let control_files = [
        library_root.join("import.json"),
        state_directory(&options.game_root)
            .join("mods")
            .join(&package_id)
            .join("mod.json"),
    ];
    let swap = PendingSourceSwap::begin(&source_root, &staged_source, &package_id, &control_files)?;
    let finished = (|| -> Result<(PackageReport, InstallPlan), AppError> {
        // A package that carries archives inside it was analysed while the
        // nested payload was still opaque, so its plan describes the carrier
        // rather than the content. Extraction flattens those archives;
        // re-analyse the deployed source so the roots describe what a run will
        // actually copy. The package path (and therefore the id) stays the
        // imported one.
        let nested = report
            .entries
            .iter()
            .any(|entry| !entry.is_dir && is_nested_archive_entry(&entry.path));
        let (report, plan) = if nested
        {
            let mut refreshed = analyze_package(&source_root, &options.game_root)?;
            refreshed.package = report.package.clone();
            let mut refreshed_options = options.clone();
            refreshed_options.includes = plan.included_options.iter().cloned().collect();
            // The outer archive hid the nested payload's options, so
            // `--all-options` applies to the content it actually carries.
            if include_all_options
            {
                refreshed_options
                    .includes
                    .extend(detected_option_sources(&refreshed));
            }
            let refreshed_plan =
                build_install_plan_with_id(&refreshed, &refreshed_options, as_id);
            (refreshed, refreshed_plan)
        }
        else
        {
            (report, plan)
        };
        write_import_manifest(ImportManifestRequest {
            package,
            library_root: &library_root,
            report: &report,
            plan: &plan,
            source_root: &source_root,
        })?;
        write_mod_config_json_with_source_mode(
            &report,
            &plan,
            Some(&source_root),
            if refresh_roots
            {
                RootRefresh::Refresh
            }
            else
            {
                RootRefresh::Keep
            },
        )?;
        return Ok((report, plan));
    })();
    let (report, plan) = match finished
    {
        Ok(done) => {
            swap.commit();
            done
        }
        Err(err) => {
            if let Err(restore) = swap.abandon()
            {
                return Err(err.context(format!(
                    "the import failed and restoring the previous library source of `{package_id}` also failed ({restore})"
                )));
            }
            return Err(err);
        }
    };
    if let Err(err) = record_import_display(&options.game_root, &package_id)
    {
        log_warn!("display metadata not saved for {package_id}: {err}");
    }
    if let Err(err) =
        super::game_compat::apply_readme_compat_heuristic(&options.game_root, &package_id, &source_root)
    {
        log_warn!("readme compatibility heuristic not saved for {package_id}: {err}");
    }
    crate::progressln!("imported: {package_id}");
    crate::progressln!("source : {}", source_root.display());
    let manual_steps = super::manual_steps::final_manual_payloads(&report, &plan).len();
    if manual_steps > 0
    {
        crate::progressln!(
            "manual steps: {manual_steps} file(s) need an external tool; see `mod info {package_id}`"
        );
    }
    return Ok(());
}

/// Record the local, readable presentation for a freshly imported mod, then
/// enrich it from an already-confirmed hosted source. Hosted failures are
/// warnings and never turn a successful import into a failure.
fn record_import_display(game_root: &Path, mod_id: &str) -> Result<(), AppError>
{
    let state_root = state_directory(game_root);
    let config_path = state_root.join("mods").join(mod_id).join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let mut records = read_display_meta(&state_root);
    let record = super::display_meta::local_record(&state_root, &config, records.get(mod_id));
    records.insert(mod_id.to_string(), record);
    write_display_meta(&state_root, &records)?;
    if crate::settings::hosted_metadata_on_import()
    {
        let ids = vec![mod_id.to_string()];
        let _ = refresh_display_metadata(
            game_root,
            Some(&ids),
            DisplayRefreshOptions {
                network: true,
                require_confirmed: true,
                force: false,
            },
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

/// Swap in a staged source with no control files to restore: a test helper
/// for the swap itself. Production callers use [`PendingSourceSwap`] so a
/// later failure can put the previous source and control files back.
#[cfg(test)]
pub(crate) fn replace_import_source(
    source_root: &Path,
    staged_source: &Path,
    package_id: &str,
) -> Result<(), AppError>
{
    PendingSourceSwap::begin(source_root, staged_source, package_id, &[])?.commit();
    return Ok(());
}

/// A library source swapped in by an import that has not finished. Until
/// `commit`, the previous source is kept aside and the import's control files
/// (import.json, mod.json) are remembered, so `abandon` returns the mod to
/// exactly its state before the import. Without this, a failure after the
/// swap (re-analysis, the manifest or mod.json write) left the new files
/// beside the old roots, and a run deployed them by roots that do not
/// describe them.
pub(crate) struct PendingSourceSwap
{
    source_root: PathBuf,
    replaced: Option<PathBuf>,
    control_files: Vec<(PathBuf, Option<Vec<u8>>)>,
}

impl PendingSourceSwap
{
    pub(crate) fn begin(
        source_root: &Path,
        staged_source: &Path,
        package_id: &str,
        control_files: &[PathBuf],
    ) -> Result<Self, AppError>
    {
        let mut remembered = Vec::new();
        for path in control_files
        {
            if path.is_file()
            {
                let bytes = fs::read(path).with_context(|| format!("read {}", path.display()))?;
                remembered.push((path.clone(), Some(bytes)));
            }
            else if !path.exists()
            {
                remembered.push((path.clone(), None));
            }
        }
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
        if let Err(err) = fs::rename(staged_source, source_root)
        {
            let previous_source = PreviousSourceState::from_exists(had_previous_source);
            restore_previous_source(source_root, &replaced_source, previous_source)?;
            return Err(AppError::Io(err));
        }
        return Ok(Self {
            source_root: source_root.to_path_buf(),
            replaced: had_previous_source.then_some(replaced_source),
            control_files: remembered,
        });
    }

    /// The import finished: the previous source is no longer needed. Failing
    /// to delete it leaves a `.replaced-source-*` directory gc sweeps.
    pub(crate) fn commit(self)
    {
        if let Some(replaced) = &self.replaced
            && let Err(err) = remove_directory_if_exists(replaced)
        {
            log_warn!("could not remove the replaced library source {}: {err}", replaced.display());
        }
    }

    /// Put back the previous source and control files.
    pub(crate) fn abandon(self) -> Result<(), AppError>
    {
        let previous_source = PreviousSourceState::from_exists(self.replaced.is_some());
        let replaced = self.replaced.clone().unwrap_or_default();
        restore_previous_source(&self.source_root, &replaced, previous_source)?;
        for (path, previous) in &self.control_files
        {
            match previous
            {
                Some(bytes) => {
                    if fs::read(path).ok().as_deref() != Some(bytes.as_slice())
                    {
                        write_bytes_atomic(path, bytes)?;
                    }
                }
                None => {
                    if path.is_file()
                    {
                        fs::remove_file(path)
                            .with_context(|| format!("remove {}", path.display()))?;
                    }
                }
            }
        }
        return Ok(());
    }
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

/// The analyzed import written into the mod library.
struct ImportManifestRequest<'a>
{
    package: &'a Path,
    library_root: &'a Path,
    report: &'a PackageReport,
    plan: &'a InstallPlan,
    source_root: &'a Path,
}

fn write_import_manifest(
    request: ImportManifestRequest<'_>,
) -> Result<(), AppError>
{
    let ImportManifestRequest {
        package,
        library_root,
        report,
        plan,
        source_root,
    } = request;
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

    /// Fixture values: the import manifest/plan under judgment is what these name.
    const SAMPLE_IMPORTED_UNIX: u64 = 1234;
    const SAMPLE_ENTRY_COUNT: usize = 9;
    const SAMPLE_OPERATION_COUNT: usize = 7;
    const SAMPLE_FILE_COUNT: usize = 2;
    const SAMPLE_WIDE_FILE_COUNT: usize = 3;
    use crate::workspace::live_package::{
        package_is_live_inside_game, root_drift, root_key, suggested_includes,
    };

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
        // Minified, fields reordered, whitespace stripped — the old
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
        assert_eq!(manifest.imported_unix, SAMPLE_IMPORTED_UNIX);
        assert_eq!(manifest.entry_count, SAMPLE_ENTRY_COUNT);
        assert_eq!(manifest.operation_count, SAMPLE_OPERATION_COUNT);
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
        assert_eq!(plan.operations[0].file_count, SAMPLE_FILE_COUNT);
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
    fn a_live_folder_named_by_another_spelling_of_its_path_is_still_refused()
    {
        // The guard compared path text. Run from the game folder,
        // `import modloader\MyMod` (or a path through `..`) named the adopted
        // folder differently, passed, and copied it into the library as a
        // second mod deploying over the same folder.
        let stamp = format!("{}-{}", std::process::id(), unix_now());
        let relative_root = PathBuf::from("target").join(format!("live-guard-{stamp}"));
        let game_root = std::path::absolute(&relative_root).expect("absolute game root");
        let live = game_root.join("modloader").join("MyMod");
        fs::create_dir_all(&live).expect("create live folder");
        fs::write(live.join("a.dff"), b"x").expect("write live folder");
        let config_dir = state_directory(&game_root).join("mods").join("local_mymod");
        fs::create_dir_all(&config_dir).expect("create config dir");
        fs::write(
            config_dir.join("mod.json"),
            serde_json::json!({"version": 1, "id": "local_mymod", "package": live, "source_root": live})
                .to_string(),
        )
        .expect("write config");

        for package in [
            relative_root.join("modloader").join("MyMod"),
            game_root.join("modloader").join("Other").join("..").join("MyMod"),
        ]
        {
            assert!(
                crate::workspace::live_package::refuse_live_reimport(&game_root, &package, "mymod")
                    .is_err(),
                "{} is the adopted folder",
                package.display()
            );
        }
        fs::remove_dir_all(&game_root).expect("remove fixture");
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
        assert_eq!(plan.operations[0].file_count, SAMPLE_WIDE_FILE_COUNT);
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
    fn a_different_package_with_the_same_safe_id_does_not_replace_the_first()
    {
        // Fully non-ASCII names sanitize to the same id (`unnamed`); a second,
        // different mod must not be imported over the first as its "update".
        let root = test_root("import_id_collision");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let cars = root.join("Машины");
        fs::create_dir_all(cars.join("modloader").join("cars")).expect("create fixture");
        fs::write(cars.join("modloader").join("cars").join("car.dff"), b"car").expect("write fixture");
        let guns = root.join("Оружие");
        fs::create_dir_all(guns.join("modloader").join("guns")).expect("create fixture");
        fs::write(guns.join("modloader").join("guns").join("gun.dff"), b"gun").expect("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        import_package_with_options(
            &cars,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
        .expect("import the first mod");
        let error = import_package_with_options(
            &guns,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
            .expect_err("a different package must not take over the first mod's id");
        assert!(error.to_string().contains("--as"), "the refusal names the way out: {error}");

        let library = state_directory(&game_root).join("library").join("unnamed").join("source");
        assert!(
            library.join("modloader").join("cars").join("car.dff").is_file(),
            "the first mod's library source is untouched"
        );
        assert!(!library.join("modloader").join("guns").exists());

        // Re-importing the same package is still an update of that mod.
        import_package_with_options(
            &cars,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
        .expect("re-import the first mod");
        remove_directory_if_exists(&root).expect("remove fixture");
    }

    #[test]
    fn a_reimport_that_fails_after_the_source_swap_leaves_the_mod_as_it_was()
    {
        // The new library source was swapped in before import.json and
        // mod.json were written; a failure after the swap left new files
        // beside a new import.json and the old mod.json, so a run deployed
        // the new files by the old roots. Here the mod.json write fails.
        let root = test_root("import_atomic_swap");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let package = root.join("Pack");
        let payload = package.join("modloader").join("pack");
        fs::create_dir_all(&payload).expect("create fixture");
        fs::write(payload.join("a.dff"), b"v1").expect("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options(
            &package,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
        .expect("import v1");
        let state = state_directory(&game_root);
        let library = state.join("library").join("pack");
        let manifest_v1 = fs::read(library.join("import.json")).expect("read import.json");

        fs::write(payload.join("a.dff"), b"v2-changed").expect("write v2");
        fs::write(payload.join("b.dff"), b"new").expect("write v2");
        let config = state.join("mods").join("pack").join("mod.json");
        let set_read_only = |read_only: bool| {
            let mut permissions = fs::metadata(&config).expect("stat").permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(read_only);
            fs::set_permissions(&config, permissions).expect("set permissions");
        };
        set_read_only(true);

        import_package_with_options(
            &package,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
            .expect_err("the mod.json write fails");
        set_read_only(false);

        assert_eq!(
            fs::read(library.join("source").join("modloader").join("pack").join("a.dff"))
                .expect("read library source"),
            b"v1",
            "the previous library source is back"
        );
        assert!(!library.join("source").join("modloader").join("pack").join("b.dff").exists());
        assert_eq!(
            fs::read(library.join("import.json")).expect("read import.json"),
            manifest_v1,
            "import.json describes the source that is in place"
        );
        remove_directory_if_exists(&root).expect("remove fixture");
    }

    #[test]
    fn an_update_imported_under_the_mods_id_keeps_its_chosen_options()
    {
        // An update archive is named for its release (`SkyGFX-4.2b`) and is
        // imported with the mod's id (`--as skygfx`). The stored option
        // selection was looked up by the archive's own name, so it came back
        // empty and the update silently dropped the options the user chose.
        let root = test_root("update_keeps_options");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let package = root.join("SkyGFX-4.2b");
        fs::create_dir_all(package.join("modloader").join("skygfx")).expect("create fixture");
        fs::write(package.join("modloader").join("skygfx").join("a.dff"), b"a").expect("write fixture");
        let config = state_directory(&game_root).join("mods").join("skygfx").join("mod.json");
        fs::create_dir_all(config.parent().expect("parent")).expect("create fixture");
        fs::write(
            &config,
            r#"{"version":1,"id":"skygfx","package":"SkyGFX-4.1.zip","included_options":["Optionals/HD"]}"#,
        )
        .expect("write the mod's stored selection");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let prepared = prepare_import_with_id(
            &package,
            &options,
            OptionSelection::DeclaredOnly,
            Some("skygfx"),
        )
            .expect("prepare the update");
        assert_eq!(
            prepared.plan.included_options,
            vec!["Optionals/HD".to_string()],
            "the mod's chosen options carry over to its update"
        );
        remove_directory_if_exists(&root).expect("remove fixture");
    }

    #[test]
    fn package_identity_keeps_folder_dots_and_ignores_case_and_separators()
    {
        let name = |text: &str| package_identity_name(Path::new(text));
        assert_ne!(name("D:/mods/HD.Weapons"), name("D:/mods/HD.Vehicles"));
        assert_ne!(name("D:/mods/Машины.7z"), name("D:/mods/Оружие.7z"));
        assert_eq!(name("D:/mods/My Mod.zip"), name("E:/downloads/my_mod.zip"));
        assert_eq!(name("D:/mods/SkyGfx.7z"), name("D:/mods/SkyGfx"));
    }

    #[test]
    fn all_options_reaches_the_options_of_an_archive_inside_the_package()
    {
        // outer.zip holds only inner.zip. `--all-options` collected the
        // options of the outer archive (none); after extraction the package
        // was re-analysed, but the inner archive's Optional/ was planned
        // without being included, so --all-options left it out.
        use std::io::Write;
        let zip_bytes = |entries: &[(&str, &[u8])]| -> Vec<u8> {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, bytes) in entries
            {
                zip.start_file(*name, zip::write::SimpleFileOptions::default())
                    .expect("start entry");
                zip.write_all(bytes).expect("write entry");
            }
            return zip.finish().expect("finish zip").into_inner();
        };
        let root = test_root("all_options_nested");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let inner = zip_bytes(&[
            ("CLEO/main.cs", b"main"),
            ("Optional/CLEO/extra.cs", b"extra"),
        ]);
        let package = root.join("outer.zip");
        fs::write(&package, zip_bytes(&[("inner.zip", &inner)])).expect("write package");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        import_package_with_options(
            &package,
            &options,
            OptionSelection::IncludeAll,
            RootRefresh::Keep,
        )
        .expect("import");

        let config = read_mod_config_json(
            &state_directory(&game_root).join("mods").join("outer").join("mod.json"),
        )
        .expect("read config");
        assert!(
            config
                .included_options
                .iter()
                .any(|option| option.to_ascii_lowercase().contains("optional")),
            "included: {:?}, available: {:?}",
            config.included_options,
            config.available_options
        );
        remove_directory_if_exists(&root).expect("remove fixture");
    }

    #[test]
    fn a_readme_ending_in_a_dos_end_of_file_mark_still_imports()
    {
        // Readme instructions are recorded in the generated mod.json. A
        // trailing \x1a reached it unescaped, the JSON was invalid, and the
        // import failed with "generated mod json is invalid" on every retry.
        let root = test_root("readme_control_character");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let package = root.join("DosMod");
        fs::create_dir_all(package.join("CLEO")).expect("create fixture");
        fs::write(package.join("CLEO").join("x.cs"), b"script").expect("write fixture");
        fs::write(
            package.join("Readme.txt"),
            b"Copy the CLEO folder to your GTA SA folder.\x1a",
        )
        .expect("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        import_package_with_options(
            &package,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
        .expect("import");

        assert!(state_directory(&game_root).join("mods").join("dosmod").join("mod.json").is_file());
        remove_directory_if_exists(&root).expect("remove fixture");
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
        let prepared = prepare_import(&source, &options, OptionSelection::DeclaredOnly)
            .expect("preview plan");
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
        // `install --permanent` orders the plan for apply; that must keep the
        // overlay after its base too.
        let mut plan = plan;
        crate::planning::sort_operations_for_apply(&mut plan);
        let applied = |source: &str| {
            return plan
                .operations
                .iter()
                .position(|operation| operation.source_root.eq_ignore_ascii_case(source))
                .unwrap_or_else(|| panic!("no operation for {source}"));
        };
        assert!(
            applied("Base") < applied("Alt"),
            "apply ordering must not move the overlay before its base: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
}
