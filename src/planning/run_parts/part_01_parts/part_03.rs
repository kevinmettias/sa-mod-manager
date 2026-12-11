
/// The destination keys one install root contributes to a winner claim.
fn root_winner_destinations(
    root: &ModInstallRootJson,
    scan: WinnerRootScan<'_>,
) -> BTreeSet<String>
{
    let WinnerRootScan {
        source_root,
        game_root,
        skip_files,
    } = scan;
    let Ok(source_rel) = path_from_package_root(&root.source) else {
        return BTreeSet::new();
    };
    let Ok(target_rel) = path_from_package_root(&root.target) else {
        return BTreeSet::new();
    };
    let source = source_root.join(source_rel);
    let target_root = game_root.join(target_rel);
    let single_file = source.is_file();
    let files = if single_file
    {
        vec![source.clone()]
    }
    else
    {
        collect_files_recursive(&source).unwrap_or_default()
    };
    let mut destinations = BTreeSet::new();
    for file in files
    {
        if is_runtime_layer_file(&file) || is_save_file(&file, game_root)
        {
            continue;
        }
        let install_root_relative_value = install_root_relative(&file, &source, if single_file { RootShape::SingleFile } else { RootShape::Tree });
        if should_skip_file(skip_files, &install_root_relative_value)
        {
            continue;
        }
        let destination = install_root_destination(&file, &source, &target_root, if single_file { RootShape::SingleFile } else { RootShape::Tree });
        let winner_destination_key_value = winner_destination_key(&destination, game_root);
        destinations.insert(winner_destination_key_value);
    }
    return destinations;
}

/// A profile's winner claims with the destinations each named winner provides.
struct WinnerRules<'a>
{
    claims: &'a BTreeMap<String, String>,
    provides: &'a WinnerProvides,
}

/// Profile `winners` map: destination pattern → mod id that should win.
fn extract_profile_winners(
    extra: &BTreeMap<String, serde_json::Value>,
) -> BTreeMap<String, String>
{
    return extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
        .map(|object| {
            object
                .iter()
                .filter_map(|(pattern, winner)| {
                    winner
                        .as_str()
                        .map(|winner| (pattern.clone(), winner.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
}

/// The profile's `winners` rules (target pattern → mod id), as a run reads
/// them.
pub(crate) fn profile_winners(profile: &ProfileJson) -> BTreeMap<String, String>
{
    return extract_profile_winners(&profile.extra);
}

/// The profile's `skip_files` patterns, as a run reads them: files no run
/// copies, whichever mod ships them.
pub(crate) fn profile_skip_files(profile: &ProfileJson) -> Vec<String>
{
    return extract_profile_list(&profile.extra, "skip_files");
}

/// Read a string array such as `skip_files` from the profile's unmodeled map.
fn extract_profile_list(
    extra: &BTreeMap<String, serde_json::Value>,
    key: &str,
) -> Vec<String>
{
    return extra
        .get(key)
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .collect()
        })
        .unwrap_or_default();
}

struct RunJournalHeader<'a>
{
    txid: &'a str,
    profile_name: &'a str,
}

fn write_profile_mod_start(
    journal: &mut fs::File,
    entry: &ProfileModEntry,
) -> Result<(), AppError>
{
    writeln!(
        journal,
        "profile_mod={}|{}|{}",
        escape_value(&entry.id),
        entry.load_order,
        escape_value(&entry.config.display().to_string())
    )?;
    return Ok(());
}

/// Whether a run deploys a profile-enabled mod with this config: one marked
/// `needs-review`, or disabled in its own mod.json, is skipped (see
/// [`apply_profile_mod_for_run`]). Preflight, the conflict index and the
/// dependency checks reason about the same set, so a mod the run skips never
/// satisfies another's requirement or wins a file it does not copy.
pub(crate) fn mod_config_deploys(config: &ModConfigJson) -> bool
{
    return config.enabled && config.review.as_deref() != Some("needs-review");
}

fn apply_profile_mod_for_run(
    entry: &ProfileModEntry,
    paths: RunPaths<'_>,
    journal: &mut fs::File,
    rules: RunRules<'_>,
) -> Result<(), AppError>
{
    let RunPaths {
        game_root,
        backup_root,
    } = paths;
    let RunRules {
        skip_files,
        winners,
    } = rules;
    let config = read_mod_config_json(&entry.config)?;
    if config.review.as_deref() == Some("needs-review")
    {
        writeln!(
            journal,
            "blocked_review={}|{}",
            escape_value(&config.id),
            escape_value(config.shape.as_deref().unwrap_or("unknown"))
        )?;
        log_warn!(
            "skipped {}: package shape {} requires review before it can run",
            config.id,
            config.shape.as_deref().unwrap_or("unknown")
        );
        return Ok(());
    }
    if !config.enabled
    {
        return Ok(());
    }
    let staging_root = staging_root_for_mod_config(&config, game_root)?;
    // Roots copy in the mod's configured order: the planner puts an overlay
    // after the tree it overlays, so a later root wins a shared file. This is
    // the same resolution preflight, the content index and VFS use.
    let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
    let mut run_context = RunInstallContext {
        game_root,
        backup_root,
        journal,
    };
    for root in roots
    {
        apply_run_install_root(
            &root,
            &staging_root,
            &mut run_context,
            RunRootScope {
                skip_files,
                winners,
                mod_id: &entry.id,
            },
        )?;
    }
    return Ok(());
}

fn staging_root_for_mod_config(
    config: &ModConfigJson,
    game_root: &Path,
) -> Result<PathBuf, AppError>
{
    return if let Some(source_root) = &config.source_root
    {
        Ok(source_root.clone())
    }
    else if config.package.is_dir()
    {
        Ok(config.package.clone())
    }
    else
    {
        extract_archive_to_named_staging(&config.package, game_root, &config.id)
    };
}

/// The per-run rules one install root is applied under.
struct RunRootScope<'a>
{
    skip_files: &'a [String],
    winners: &'a WinnerRules<'a>,
    mod_id: &'a str,
}

fn apply_run_install_root(
    root: &ModInstallRootJson,
    staging_root: &Path,
    context: &mut RunInstallContext,
    scope: RunRootScope<'_>,
) -> Result<(), AppError>
{
    let RunRootScope {
        skip_files,
        winners,
        mod_id,
    } = scope;
    if root.kind.eq_ignore_ascii_case("bootstrap")
    {
        write_blocked_bootstrap(context.journal, BlockedBootstrapEntry { source: &root.source, target: &root.target })?;
        return Ok(());
    }

    let source_abs = staging_root.join(path_from_package_root(&root.source)?);
    if !source_abs.exists()
    {
        write_missing_source(context.journal, &source_abs)?;
        return Ok(());
    }
    let target_root = context
        .game_root
        .join(path_from_package_root(&root.target)?);
    let mut copy_context = CopyJournalContext {
        game_root: context.game_root,
        backup_root: context.backup_root,
        journal: context.journal,
    };
    let policy = CopyPolicy {
        skip: skip_files,
        winners: if winners.claims.is_empty() {
            None
        } else {
            Some(winners.claims)
        },
        winner_provides: Some(winners.provides),
        mod_id,
    };
    return apply_copy_tree_with_journal_and_policy(
        &source_abs,
        &target_root,
        &mut copy_context,
        Some(&policy),
    );
}

fn write_blocked_bootstrap(journal: &mut fs::File, entry: BlockedBootstrapEntry<'_>) -> Result<(), AppError>
{
    let source = entry.source;
    let target = entry.target;
    writeln!(
        journal,
        "blocked_bootstrap={}|{}",
        escape_value(source),
        escape_value(target)
    )?;
    return Ok(());
}

struct BlockedBootstrapEntry<'a>
{
    source: &'a str,
    target: &'a str,
}

fn write_missing_source(journal: &mut fs::File, source_abs: &Path) -> Result<(), AppError>
{
    writeln!(
        journal,
        "missing_source={}",
        escape_value(&source_abs.display().to_string())
    )?;
    return Ok(());
}

/// Roll back a partially-materialized run and return the error to surface.
///
/// Returns the original `materialize_error` when rollback succeeds, or a
/// combined error when rollback itself fails. Returning [`AppError`] directly
/// (rather than `Result`) makes "this function always yields an error" a
/// type-level guarantee, so the caller needs no `unreachable!`.
fn rollback_failed_materialization(
    game_root: &Path,
    journal_path: &Path,
    mut journal: fs::File,
    materialize_error: AppError,
) -> AppError
{
    let flush_result = journal.flush();
    drop(journal);

    let rollback_result = match flush_result {
        Ok(()) => rollback_journal(journal_path, game_root),
        Err(err) => Err(AppError::Io(err)),
    };

    return match rollback_result
    {
        Ok(()) => materialize_error,
        Err(rollback_error) => AppError::Usage(format!(
            "failed to materialize profile: {materialize_error}; rollback also failed: {rollback_error}; journal: {}",
            journal_path.display()
        )),
    };
}

/// Express the profile's load order as a native ModLoader profile in
/// `modloader/modloader.ini`, so ModLoader's own per-folder priority — the thing
/// that actually decides which sandboxed mod wins a shared asset — matches the
/// order the user set. Written into a manager-owned `SAMM_<profile>` profile
/// (inheriting the user's `Default`) and activated per launch with `-modprof`, so
/// the user's own ModLoader config is never disturbed. A no-op when the profile
/// has no modloader-sandboxed mods or the file already reflects the same order.
struct ModLoaderPriorityRunContext<'a>
{
    entries: &'a [ProfileModEntry],
    profile_name: &'a str,
    game_root: &'a Path,
    backup_root: &'a Path,
    activate: bool,
}
