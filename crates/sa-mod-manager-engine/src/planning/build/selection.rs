//! What the caller's includes, excludes and option choices select, and the warnings for those that select nothing.

use super::{BTreeSet, is_path_within, InstallPlan, PackageReport, PlanBuildContext, normalize_path, is_path_under_folder, InstallOperation};

/// Whether `path` is an excluded install root or lies inside one: an excluded
/// folder takes everything under it. Matched as an exact root only, excluding
/// `modloader` left `modloader/CarA` and `modloader/CarB` installing.
pub(crate) fn is_excluded_path(path: &str, excludes: &BTreeSet<String>) -> bool
{
    return excludes.iter().any(|exclude| is_path_within(path, exclude));
}

/// Report each exclude that lies strictly inside a root the plan installs
/// whole (a readme's "copy the modloader folder" merges the folders `plan`
/// lists): the run copies that root entire, so the exclude cannot apply, and
/// it was dropped without a word while the folder installed anyway.
pub(super) fn warn_unapplied_excludes(plan: &mut InstallPlan, excludes: &BTreeSet<String>)
{
    for exclude in excludes
    {
        let enclosing = plan
            .operations
            .iter()
            .find(|operation| is_path_within(exclude, &operation.source_root));
        if let Some(operation) = enclosing
        {
            plan.selection_warnings.push(format!(
                "--exclude `{exclude}` was not excluded: it lies inside install root `{}`, which installs whole; exclude that root instead",
                operation.source_root
            ));
        }
    }
}

/// Report each include that names no file or folder of the package. Option
/// names keep the package's own folders (`Car Pack v2/Optional/HD`), so a
/// shorter spelling selected nothing, said nothing, and an import stored
/// the choice without the option it meant.
pub(super) fn warn_unmatched_includes(plan: &mut InstallPlan, report: &PackageReport, includes: &BTreeSet<String>)
{
    for include in includes
    {
        let names_files = report.entries.iter().any(|entry| is_path_within(&entry.path, include));
        if names_files
        {
            continue;
        }
        let options = if report.option_groups.is_empty()
        {
            "this package has no options".to_string()
        }
        else
        {
            format!("its options are: {}", report.option_groups.join(", "))
        };
        plan.selection_warnings.push(format!(
            "--include `{include}` names nothing in this package, so nothing was included; {options}"
        ));
    }
}

/// The caller's includes that select an option folder inside an optional
/// payload root (the payload is a choice; install only what was chosen).
pub(super) fn selected_option_sources(source: &str, context: &PlanBuildContext<'_>) -> Vec<String>
{
    return context
        .options
        .includes
        .iter()
        .map(|include| normalize_path(include))
        .filter(|include| is_path_under_folder(include, source))
        .filter(|include| is_optional_source(include, &context.report.option_groups))
        .collect();
}

pub(super) fn is_optional_source(source: &str, option_groups: &[String]) -> bool
{
    let source_lower = source.to_ascii_lowercase();
    if option_groups.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        source_lower == option
            || source_lower.starts_with(&(option.clone() + "/"))
            || option.starts_with(&(source_lower.clone() + "/"))
    })
    {
        return true;
    }
    // Fall back to path *segments*, never arbitrary substrings: a file named
    // `ExtendedCameraSettings.asi` is payload, not an option folder.
    return source_lower.split('/').any(|segment| {
        matches!(
            segment,
            "optional" | "optionals" | "optional files" | "bonus" | "recommended" | "settings"
        )
    });
}

/// The option groups the plan leaves out, judged by the same rule that
/// decides whether it installs them: an include in any case, or one of a
/// parent folder, selects an option.
/// The caller's includes, and for a wrap the options its recorded roots
/// install: the wrap carries the choice the exporting game made as roots,
/// not as includes, and an imported mod must still list it as chosen.
pub(super) fn includes_with_recorded_choices(
    report: &PackageReport,
    operations: &[InstallOperation],
    includes: &BTreeSet<String>,
) -> BTreeSet<String>
{
    let mut chosen = includes.clone();
    if report.manifest_roots.is_empty()
    {
        return chosen;
    }
    for option in &report.option_groups
    {
        let option_key = normalize_path(option).to_ascii_lowercase();
        let installed = operations.iter().any(|operation| {
            let source = normalize_path(&operation.source_root).to_ascii_lowercase();
            return source == option_key || source.starts_with(&format!("{option_key}/"));
        });
        if installed
        {
            chosen.insert(option.clone());
        }
    }
    return chosen;
}

pub(super) fn skipped_options(report: &PackageReport, includes: &BTreeSet<String>) -> Vec<String>
{
    return report
        .option_groups
        .iter()
        .filter(|option| !is_option_selected(includes, option, &report.option_groups))
        .cloned()
        .collect();
}

/// Whether the user selected an option, or a parent folder of it. Choosing a
/// language or option container selects its subtree; requiring every nested
/// path to be listed separately makes a container include impossible.
pub(super) fn is_option_selected(includes: &BTreeSet<String>, source: &str, option_groups: &[String]) -> bool
{
    let source = normalize_path(source);
    let source_key = source.to_ascii_lowercase();
    return includes.iter().any(|include| {
        let include = normalize_path(include);
        let include_key = include.to_ascii_lowercase();
        let selects = source_key == include_key
            || source_key.starts_with(&(include_key.clone() + "/"));
        if !selects
        {
            return false;
        }
        // A nested option group is its own choice: selecting the parent
        // language must not pull in every settings variant under it.
        return !option_groups.iter().any(|option| {
            let option_key = normalize_path(option).to_ascii_lowercase();
            return option_key.starts_with(&(include_key.clone() + "/"))
                && option_key != source_key
                && source_key.starts_with(&(option_key.clone() + "/"));
        });
    });
}

/// Whether a caller's include selection names this source (an exact path or a
/// folder containing it).
pub(super) fn is_include_naming_source(includes: &BTreeSet<String>, source: &str) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    return includes.iter().any(|include| {
        let include = normalize_path(include).to_ascii_lowercase();
        return source == include || source.starts_with(&format!("{include}/"));
    });
}

pub(super) fn is_source_inside_option(option_groups: &[String], source: &str) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    return option_groups.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        source == option || source.starts_with(&(option + "/"))
    });
}
