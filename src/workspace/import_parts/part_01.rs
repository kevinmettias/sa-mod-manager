use crate::prelude::*;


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
    pub(crate) fn has_all_inclusions(self) -> bool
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
    pub(crate) fn is_refreshing(self) -> bool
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

/// The analysis and plan an import would use, produced without writing to the
/// library, a profile or the game. A package that carries archives is unpacked
/// into scratch for the analysis, which is removed afterwards.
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
    let live = super::live_package::is_package_live_inside_game(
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
        "dry run: nothing imported or written; run `import \"{}\" --refresh-roots` to adopt these roots",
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

/// Analyze a package and return the identity and plan a typed import operation
/// will bind. The same analysis and refusals are used by real imports.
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
        warnings: prepared.plan.selection_warnings.iter().chain(&prepared.plan.warnings).cloned().collect(),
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
        include_all_options: include_all_options.has_all_inclusions(),
        refresh_roots: refresh_roots.is_refreshing(),
        as_id: None,
    });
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

/// The id an import of `package` uses when it is given none: the id its mod
/// was imported under before names in other scripts were read, when there is
/// one, else today's reading of its name. What looks up a package's mod (the
/// UI's review and readme proposals) must find the mod an import updates.
pub(crate) fn import_mod_id(game_root: &Path, package: &Path) -> String
{
    return earlier_reading_id(game_root, package).unwrap_or_else(|| package_id(package));
}

/// The id this package's mod was imported under before names in other
/// scripts were read, when it differs from today's and the mod there is
/// this package's.
fn earlier_reading_id(game_root: &Path, package: &Path) -> Option<String>
{
    let stem = package.file_stem().and_then(OsStr::to_str).unwrap_or("package");
    let earlier = crate::reporting::ascii_only_safe_name(stem);
    if earlier == package_id(package)
    {
        return None;
    }
    let config_path = state_directory(game_root).join("mods").join(&earlier).join("mod.json");
    let config = read_mod_config_json(&config_path).ok()?;
    let same_package = package_identity_name(&config.package) == package_identity_name(package);
    return same_package.then_some(earlier);
}

/// Refuse an import whose derived id already belongs to a differently named
/// package. Ids are `safe_name` of the package name, which is lossy: a name in
/// a script ids cannot read keeps only its ASCII part (`Αυτοκίνητα v2` and
/// `Όπλα v2` are both `v2`), and accented letters drop out (`Café`, `Cafè`).
/// Importing under an existing id is an update of that mod (its
/// library source is swapped and its mod.json merged), so a second, unrelated
/// package would silently replace the first and inherit its settings. An
/// explicit `--as-id` id skips this check: the caller has said which mod it is.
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
        "mod id `{package_id}` already belongs to {}, and {} is a different package; import it under its own id with --as-id <id>, or pass --as-id {package_id} if it is an update of that mod",
        existing.package.display(),
        package.display()
    )));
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
    // Analyze what the import deploys: the content of an archive the package
    // carries, so a preview and the plan an operation authorizes describe the
    // files a deployment copies rather than one opaque archive.
    let analyzed = analyze_package(package, &options.game_root)?;
    let report = crate::parsing::deployed_package_report(
        analyzed,
        |unpacked| analyze_package(unpacked, &options.game_root),
    )?;
    if is_installer_payload(&report.entries)
    {
        return Err(AppError::Usage(format!(
            "{} is an executable installer payload, not a mod archive; run its installer manually and import the extracted mod folder instead",
            package.display()
        )));
    }
    if is_openiv_package(&report.entries)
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
    if include_all_options.has_all_inclusions()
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
    super::mod_config::apply_stored_includes(
        &mut effective_options.includes,
        &options.game_root,
        &mod_id,
        &report.option_groups,
    );
    let plan = build_install_plan_with_id(&report, &effective_options, id_override);
    return Ok(PreparedImport { report, plan });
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

fn import_plan_digest(
    package_identity: &str,
    plan: &InstallPlan,
) -> Result<String, AppError>
{
    use super::content_identity::sha256_bytes;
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
