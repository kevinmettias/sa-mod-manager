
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
    // The package path is recorded (import.json, mod.json) and later imports
    // are compared with it; as typed, a relative one named another folder
    // once read from anywhere else.
    let package = &crate::reporting::absolute_path(package.to_path_buf());
    // A mod imported before names in other scripts were read keeps the id it
    // got then (`unnamed` for `Машина.zip`): importing its package again
    // updates it, rather than adding a second copy under today's reading.
    let earlier_id = earlier_reading_id(&options.game_root, package);
    let as_id = as_id.or(earlier_id.as_deref());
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

    let staged_source = match stage_import_source(package, &library_root, &package_id)
    {
        Ok(staged) => staged,
        Err(err) =>
        {
            // A failed staging leaves no library folder for a mod that never
            // existed. `remove_dir` only removes an empty folder, so a folder
            // that already held an earlier import stays untouched.
            if let Err(cleanup_err) = fs::remove_dir(&library_root)
                && library_root.is_dir()
                && fs::read_dir(&library_root)
                    .map(|mut entries| entries.next().is_none())
                    .unwrap_or(false)
            {
                log_warn!(
                    "could not remove the empty library folder {}: {cleanup_err}",
                    library_root.display()
                );
            }
            return Err(err);
        }
    };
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
    // An option choice that selected nothing leaves the mod without that
    // content (an update that dropped the chosen option installs nothing).
    for warning in &plan.selection_warnings
    {
        log_warn!("{warning}");
    }
    let manual_steps = super::manual_steps::final_manual_payloads(&report, &plan).len();
    if manual_steps > 0
    {
        crate::progressln!(
            "manual steps: {manual_steps} file(s) need an external tool; see `mod info {package_id}`"
        );
    }
    return Ok(());
}

fn stage_import_source(
    package: &Path,
    library_root: &Path,
    package_id: &str,
) -> Result<PathBuf, AppError>
{
    // A folder reaching outside itself through a link is refused, as a run
    // refuses it, not copied without what the link holds.
    if package.is_dir()
    {
        ensure_no_reparse_points(package)?;
    }
    let staged_source = unique_import_staging_path(library_root, package_id);
    fs::create_dir_all(&staged_source)?;

    let import_result = if package.is_dir() {
        copy_tree_contents(package, &staged_source)
    } else {
        extract_archive_to_directory(package, &staged_source)
    };

    if let Err(err) = import_result.and_then(|()| crate::parsing::strip_os_metadata(&staged_source))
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
    if crate::settings::is_hosted_metadata_on_import()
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
fn is_openiv_package(entries: &[PackageEntry]) -> bool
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

const INSTALLER: [&str; 5] = ["exe", "msi", "mmrc", "bat", "cmd"];
const CONTENT: [&str; 38] = [
    "asi", "dll", "cs", "cs4", "cs3", "cleo", "dff", "txd", "col", "img", "rpf",
    "vpp_pc", "scm", "ifp", "ide", "ipl", "dat", "gxt", "wtd", "wdr", "wdd", "esp",
    "esm", "bsa", // audio, video and raw texture payloads are content too
    "wav", "ogg", "mp3", "flac", "aac", "opus", "wma", "bik", "avi", "mp4", "wmv",
    "mkv", "dds", "tga",
];
fn is_installer_payload(entries: &[PackageEntry]) -> bool
{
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
