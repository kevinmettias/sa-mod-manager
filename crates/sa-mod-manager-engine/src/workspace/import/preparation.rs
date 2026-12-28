//! Analyze a package into the plan an import would persist, refusing installer payloads, packages the game's own rules refuse, standalone tools and documentation-only packages.

use super::{PackageReport, InstallPlan, Path, CommandOptions, OptionSelection, AppError, ensure_supported_install, analyze_package, detected_option_sources, safe_name, package_id, build_install_plan_with_id, PackageEntry, BTreeSet, normalize_path, OsStr};

/// The analysis and plan an import would use, produced without writing to the
/// library, a profile or the game. A package that carries archives is unpacked
/// into scratch for the analysis, which is removed afterwards.
pub struct PreparedImport
{
    pub report: PackageReport,
    pub plan: InstallPlan,
}

#[cfg(test)]
pub(super) fn prepare_import(
    package: &Path,
    options: &CommandOptions,
    include_all_options: OptionSelection,
) -> Result<PreparedImport, AppError>
{
    return prepare_import_with_id(package, options, include_all_options, None);
}

/// Analyze a package and build the plan a real import would persist. All
/// refusals (installer payload, a package another tool applies, standalone
/// tool, nothing to install) happen here, so a preview and an import agree.
pub(super) fn prepare_import_with_id(
    package: &Path,
    options: &CommandOptions,
    include_all_options: OptionSelection,
    id_override: Option<&str>,
) -> Result<PreparedImport, AppError>
{
    ensure_supported_install(&options.game_root)?;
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
    let context = crate::game::GameContext::resolve(&options.game_root);
    if let Some((file, message)) = refused_package_file(&report.entries, &context)
    {
        return Err(AppError::Usage(format!(
            "{} cannot be imported because of `{file}`: {message}",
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
    if !matches!(include_all_options, OptionSelection::Exactly)
    {
        super::super::mod_config::apply_stored_includes(
            &mut effective_options.includes,
            &options.game_root,
            &mod_id,
            &report.option_groups,
        );
    }
    let mut plan = build_install_plan_with_id(&report, &effective_options, id_override);
    crate::planning::add_plugin_proposed_operations(&options.game_root, &report, &mut plan)?;
    return Ok(PreparedImport { report, plan });
}

/// The file that marks a package as one the game's rules refuse to import,
/// with what the rule says about it. Such a package is applied by another
/// tool, so copying its content loose would install the wrong thing. Only a
/// file at the top of the package speaks for the whole of it.
pub(super) fn refused_package_file(
    entries: &[PackageEntry],
    context: &crate::game::GameContext,
) -> Option<(String, String)>
{
    let rules = &context.compatibility()?.content.risk_rules;
    for entry in entries.iter().filter(|entry| return !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        if path.contains('/')
        {
            continue;
        }
        let lower = path.to_ascii_lowercase();
        let refusal = rules
            .iter()
            .find(|rule| return rule.refuse_import && rule.matches(&lower, &lower));
        if let Some(rule) = refusal
        {
            return Some((path, rule.message.clone()));
        }
    }
    return None;
}

/// A package whose only payload is an installer executable. Importing it would
/// copy the installer into the game instead of installing the mod; refuse and
/// require the user to run it and import the extracted result.
/// The package's root-level executable, when it is a standalone tool rather
/// than one of the target game's own executables.
pub(super) fn standalone_tool(report: &PackageReport, game_root: &Path) -> Option<String>
{
    let context = crate::game::GameContext::resolve(game_root);
    let mut executables: BTreeSet<String> = BTreeSet::new();
    if let Some(install) = context.install.as_ref()
    {
        executables.insert(install.executable.to_ascii_lowercase());
        for variant in &install.variants
        {
            for name in &variant.executables
            {
                executables.insert(name.to_ascii_lowercase());
            }
        }
    }
    let game_executables = executables;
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

pub(super) fn is_installer_payload(entries: &[PackageEntry]) -> bool
{
    let installer_extensions: std::collections::BTreeSet<String> = crate::settings::package_shape_rules()
        .iter()
        .flat_map(|rule| return rule.installer_extensions.iter().cloned())
        .collect();
    let mut content_extensions: std::collections::BTreeSet<String> =
        crate::settings::package_shape_content_extensions()
            .iter()
            .map(|extension| return extension.trim_start_matches('.').to_ascii_lowercase())
            .collect();
    for rule in crate::settings::component_rules()
    {
        for suffix in &rule.suffixes
        {
            let suffix = suffix.trim_start_matches('.').to_ascii_lowercase();
            if let Some(extension) = suffix.rsplit('.').next().filter(|extension| return !extension.is_empty())
            {
                content_extensions.insert(extension.to_string());
            }
        }
    }
    let mut has_installer = false;
    let mut has_content = false;
    for entry in entries.iter().filter(|entry| return !entry.is_dir)
    {
        let extension = Path::new(&entry.path)
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        has_installer |= installer_extensions.contains(&extension);
        has_content |= content_extensions.contains(&extension);
    }
    return has_installer && !has_content;
}
