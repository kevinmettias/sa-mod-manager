//! `deps` and `fetch`: a profile's declared requirements and downloading a dependency.

use crate::prelude::{AppError, BTreeMap, collect_declared_requirements, collect_dependency_status, DeclaredRequirement, DeclaredSatisfyReport, DependencyFetch, DependencyStatus, fetch_dependency, PathBuf, read_active_profile, safe_name, satisfy_declared_dependencies, write_catalog_template};
use super::{default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, OutputMode};

pub(super) fn handle_deps_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut declared = false;
    let mut satisfy = false;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut write_catalog: Option<PathBuf> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--declared" => declared = true,
            "--satisfy" =>
            {
                satisfy = true;
                declared = true;
            }
            "--profile" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--profile requires a name"))?;
                profile = Some(safe_name(&value));
            }
            "--write-catalog" => {
                write_catalog = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--write-catalog requires a path"))?,
                ));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
        }
    }
    if let Some(path) = write_catalog
    {
        write_catalog_template(&path)?;
        println!("wrote dependency catalog template: {}", path.display());
        println!("fill in source.url and source.sha256, then set `dependency_catalog` to this path");
    }
    if declared
    {
        let profile_name = profile.unwrap_or_else(|| read_active_profile(&game_root));
        if satisfy
        {
            let report = satisfy_declared_dependencies(&game_root, &profile_name)?;
            return print_satisfy_report(&report, OutputMode::from_json(json));
        }
        let requirements = collect_declared_requirements(&game_root, &profile_name)?;
        return print_declared_requirements(&profile_name, &requirements, OutputMode::from_json(json));
    }
    let statuses = collect_dependency_status(&game_root);
    return print_dependencies(&statuses, OutputMode::from_json(json));
}

pub(super) fn print_satisfy_report(report: &DeclaredSatisfyReport, json: OutputMode) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(report)
            .map_err(|err| AppError::Tool(format!("serialize declared dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "profile `{}`: {} declared requirement(s); {} provider(s) enabled, {} missing, {} version-mismatched, {} held back by a declared conflict",
        report.profile,
        report.requirements,
        report.enabled.len(),
        report.missing.len(),
        report.refused.len(),
        report.conflicting.len()
    );
    for enabled in &report.enabled
    {
        println!(
            "  enabled `{}` for {} -> {}",
            enabled.provider, enabled.dependent, enabled.dependency
        );
    }
    for requirement in &report.missing
    {
        print_declared_line(requirement);
    }
    for requirement in &report.refused
    {
        print_declared_line(requirement);
    }
    for requirement in &report.conflicting
    {
        print_declared_line(requirement);
    }
    return Ok(());
}

pub(super) fn print_declared_requirements(
    profile: &str,
    requirements: &[DeclaredRequirement],
    json: OutputMode,
) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(requirements)
            .map_err(|err| AppError::Tool(format!("serialize declared dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if requirements.is_empty()
    {
        println!("profile `{profile}`: no package-declared dependencies");
        return Ok(());
    }
    println!("declared dependencies for profile `{profile}`:");
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for requirement in requirements
    {
        let count = counts.entry(requirement.status.as_str()).or_default();
        *count = count.saturating_add(1);
        print_declared_line(requirement);
    }
    let summary: Vec<String> = counts
        .iter()
        .map(|(status, count)| format!("{count} {status}"))
        .collect();
    println!(
        "{} requirement(s): {}",
        requirements.len(),
        summary.join(", ")
    );
    return Ok(());
}

pub(super) fn handle_fetch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut confirmed = false;
    let mut allow_unverified = false;
    let mut url: Option<String> = None;
    let mut sha256: Option<String> = None;
    let mut id: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--yes" => confirmed = true,
            "--allow-unverified" => allow_unverified = true,
            "--url" => {
                url = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--url requires an https URL"))?,
                );
            }
            "--sha256" => {
                sha256 = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--sha256 requires a hex digest"))?,
                );
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("fetch takes exactly one dependency id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("fetch needs a dependency id; run `deps` to list ids"))?;
    let path = fetch_dependency(&game_root, &id, DependencyFetch {
        confirmed,
        allow_unverified,
        url_override: url.as_deref(),
        sha_override: sha256.as_deref(),
    })?;
    println!("downloaded: {}", path.display());
    return Ok(());
}

pub(crate) fn print_dependencies(
    statuses: &[DependencyStatus],
    json: OutputMode,
) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(statuses)
            .map_err(|err| AppError::Tool(format!("serialize dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if statuses.is_empty()
    {
        println!("no dependencies to check: no loaded package declares dependency checks for this game; list them in a dependency catalog (`deps --write-catalog <path>`)");
    }
    for status in statuses
    {
        let state = if status.found { "present" } else { "missing" };
        let optional = if status.optional { " optional" } else { "" };
        println!("{:<22} {:<8}{}  {}", status.id, state, optional, status.name);
        if !status.evidence.is_empty()
        {
            println!("  found: {}", status.evidence.join(", "));
        }
        if !status.required_by.is_empty()
        {
            println!("  required by: {}", status.required_by.join(", "));
        }
        if !status.has_source
        {
            println!("  no fetch source configured (add one in the dependency catalog)");
        }
        if !status.notes.is_empty()
        {
            println!("  note: {}", status.notes);
        }
    }
    return Ok(());
}

pub(super) fn print_declared_line(requirement: &DeclaredRequirement)
{
    let version = requirement
        .version
        .as_deref()
        .map(|version| format!(" {version}"))
        .unwrap_or_default();
    let provider = requirement
        .provider
        .as_deref()
        .map(|provider| {
            format!(
                "; provider `{provider}`{}",
                if requirement.provider_enabled {
                    ""
                } else {
                    " (disabled)"
                }
            )
        })
        .unwrap_or_default();
    println!(
        "  [{}] {} {} `{}{}`{} ({})",
        requirement.status,
        requirement.dependent,
        requirement.kind,
        requirement.dependency,
        version,
        provider,
        requirement.evidence
    );
}
