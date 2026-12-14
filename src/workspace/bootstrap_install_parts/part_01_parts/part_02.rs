/// Undo one bootstrap install: restore backed-up originals, remove files it
/// created, and leave anything changed since the install untouched.
pub(crate) fn uninstall_bootstrap(
    game_root: &Path,
    mod_id: &str,
    dry_run: DryRun,
) -> Result<BootstrapInstallReport, AppError>
{
    let dry_run = dry_run.is_check();
    let id = safe_name(mod_id);
    let _run_lock = acquire_run_lock(game_root)?;
    let state = state_directory(game_root);
    let manifest_path = state.join("bootstrap-installs").join(format!("{id}.json"));
    let journal = super::transaction::Journal::new(manifest_path.clone());
    let mut manifest: BootstrapManifest = journal
        .read("bootstrap manifest")?
        .ok_or_else(|| {
            AppError::Usage(format!(
                "no bootstrap install `{id}` at {}",
                manifest_path.display()
            ))
        })?;
    if manifest.mod_id != id
    {
        return Err(AppError::Usage(format!(
            "bootstrap manifest names `{}`, not `{id}`",
            manifest.mod_id
        )));
    }
    let mut report = BootstrapInstallReport {
        mod_id: id.clone(),
        dry_run,
        actions: Vec::new(),
        skipped: Vec::new(),
    };
    // The record stores absolute paths and lives in the game folder's own
    // state, so a copied or moved game folder carries the original's record.
    // Acting on it would restore or remove another folder's files: every file
    // it names must be in this game root, or the record is left as it is.
    for file in &manifest.files
    {
        if crate::prelude::ensure_destination_allowed(game_root, Path::new(&file.destination)).is_err()
        {
            return Err(AppError::Usage(format!(
                "bootstrap install `{id}` records {} outside {}; it belongs to another game folder (copied or moved?) and is left as it is",
                file.destination,
                game_root.display()
            )));
        }
    }
    // The record's own state decides how its files are judged, so it is read
    // before this uninstall marks it: a completed install is checked strictly,
    // an interrupted one is recovered.
    let install_state = BootstrapState::from_in_progress(manifest.in_progress);
    if install_state != BootstrapState::Installing
    {
        // Every file is checked before any changes, so an uninstall refuses
        // exactly what its dry run refuses and never stops half way.
        for file in manifest.files.iter().filter(|file| file.action != "unchanged")
        {
            ensure_unchanged_since_install(file, &PathBuf::from(&file.destination))?;
        }
    }
    if !dry_run
    {
        // An uninstall is a mutation like the install: mark the record as a
        // bootstrap operation in progress first, so a crash leaves the same
        // recoverable state and a rerun finishes the remaining files.
        manifest.in_progress = BootstrapState::Installing.is_in_progress();
        write_manifest(&manifest_path, manifest.clone())?;
    }
    for file in &manifest.files
    {
        if file.action == "unchanged"
        {
            report.actions.push(BootstrapInstallAction {
                destination: file.destination.clone(),
                action: "unchanged".to_string(),
                backup: None,
            });
            continue;
        }
        let destination = PathBuf::from(&file.destination);
        if install_state == BootstrapState::Installing
        {
            let action = recover_interrupted_file(
                &state,
                file,
                &destination,
                DryRun::from_dry_run(dry_run),
            )?;
            report.actions.push(BootstrapInstallAction {
                destination: display_destination(game_root, &destination),
                action: action.to_string(),
                backup: file.backup.clone(),
            });
            continue;
        }
        let action = if file.backup.is_some()
        {
            "restored"
        }
        else
        {
            "removed"
        };
        report.actions.push(BootstrapInstallAction {
            destination: display_destination(game_root, &destination),
            action: action.to_string(),
            backup: file.backup.clone(),
        });
        if dry_run
        {
            continue;
        }
        match &file.backup
        {
            Some(relative_backup) => restore_backup(file, &destination, &state.join(relative_backup))?,
            None => remove_installed(&destination)?,
        }
    }
    if dry_run
    {
        return Ok(report);
    }
    fs::remove_file(&manifest_path)?;
    let _ = fs::remove_dir_all(state.join("bootstrap-backups").join(&id));
    return Ok(report);
}
