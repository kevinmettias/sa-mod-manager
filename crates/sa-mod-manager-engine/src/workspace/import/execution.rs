//! Carry out an import: stage and swap the package into the library, write import.json and mod.json, and record its display metadata.

use super::{log_warn, ImportRequest, AppError, earlier_reading_id, ensure_state, OptionSelection, prepare_import_with_id, refuse_foreign_id_takeover, state_directory, fs, stage_import_source, PackageKind, PendingSourceSwap, PackageReport, InstallPlan, is_nested_archive_entry, analyze_package, detected_option_sources, build_install_plan_with_id, write_import_manifest, ImportManifestRequest, write_mod_config_json_with_source_mode, RootRefresh, Path, read_mod_config_json, read_display_meta, write_display_meta, refresh_display_metadata, DisplayRefreshOptions};

/// Whether the caller already captured the pre-import rollback version.
#[derive(Clone, Copy)]
pub(super) enum CaptureMode
{
    PreImport,
    AlreadyCaptured,
}

/// Whether the options that an earlier import stored on the mod count where the
/// request names none.
#[derive(Clone, Copy)]
pub(super) enum StoredChoice
{
    Used,
    Replaced,
}

/// Let package-declared executable plugins validate an import before staging,
/// swapping or writing any library or mod configuration.
fn validate_import(
    game_root: &Path,
    package: &Path,
    as_id: Option<&str>,
    include_all_options: bool,
    refresh_roots: bool,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_import_with_plugins(
        &spec.plugins,
        game_root,
        package,
        as_id,
        include_all_options,
        refresh_roots,
    );
}

pub(super) fn validate_import_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    package: &Path,
    as_id: Option<&str>,
    include_all_options: bool,
    refresh_roots: bool,
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateImport))
    {
        return Ok(());
    }
    let payload = serde_json::json!({
        "package": package.display().to_string(),
        "as_id": as_id,
        "include_all_options": include_all_options,
        "refresh_roots": refresh_roots,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateImport)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateImport.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid import verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the import: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

pub(super) fn import_package_with_options_as_inner(
    request: ImportRequest<'_>,
    capture_pre_import: CaptureMode,
    stored_choice: StoredChoice,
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
    validate_import(
        &options.game_root,
        package,
        as_id,
        include_all_options,
        refresh_roots,
    )?;
    ensure_state(&options.game_root)?;
    let option_selection = match (include_all_options, stored_choice)
    {
        (true, _) => OptionSelection::IncludeAll,
        (false, StoredChoice::Used) => OptionSelection::DeclaredOnly,
        (false, StoredChoice::Replaced) => OptionSelection::Exactly,
    };
    let prepared = prepare_import_with_id(package, options, option_selection, as_id)?;
    let report = prepared.report;
    let plan = prepared.plan;
    let package_id = plan.package_id.clone();
    super::super::live_package::refuse_live_reimport(&options.game_root, package, &package_id)?;
    if as_id.is_none()
    {
        refuse_foreign_id_takeover(&options.game_root, package, &package_id)?;
    }
    let library_root = state_directory(&options.game_root)
        .join("library")
        .join(&package_id);
    let source_root = library_root.join("source");
    fs::create_dir_all(&library_root)?;

    let staged_source = match stage_import_source(package, &library_root, &package_id, &options.game_root)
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
        super::super::wrap::strip_wrap_manifest(&staged_source)?;
    }
    // Keep the version being replaced as a rollback point before the source
    // swap makes it unrecoverable. Update batches capture (and persist the key)
    // themselves, so they pass `capture_pre_import = false`.
    if capture_pre_import && source_root.is_dir()
    {
        super::super::update_history::capture_current_version(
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
            let mut refreshed_plan =
                build_install_plan_with_id(&refreshed, &refreshed_options, as_id);
            crate::planning::add_plugin_proposed_operations(
                &options.game_root,
                &refreshed,
                &mut refreshed_plan,
            )?;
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
        super::super::game_compat::apply_readme_compat_heuristic(&options.game_root, &package_id, &source_root)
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
    let manual_steps = super::super::manual_steps::final_manual_payloads(&report, &plan).len();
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
pub(super) fn record_import_display(game_root: &Path, mod_id: &str) -> Result<(), AppError>
{
    let state_root = state_directory(game_root);
    let config_path = state_root.join("mods").join(mod_id).join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let mut records = read_display_meta(&state_root);
    let record = super::super::display_meta::local_record(&state_root, &config, records.get(mod_id));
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
