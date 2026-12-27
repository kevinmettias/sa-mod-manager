//! `storefront resolve`: resolve a search result to release assets or the Nexus main file without downloading it.

use super::{AppError, usage_error, parse_nexus_flag, resolve_github_package, resolve_nexus_package, print_json_report};

pub(in crate::cli) fn handle_storefront_resolve_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut github: Option<String> = None;
    let mut nexus: Option<(String, u64)> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--github" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--github requires owner/repo"));
                };
                github = Some(value);
            }
            "--nexus" => nexus = Some(parse_nexus_flag(&mut iter)?),
            other =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let resolution = match (github, nexus)
    {
        (Some(repository), None) =>
        {
            let (owner, repo) = repository.split_once('/').ok_or_else(|| {
                usage_error("--github needs owner/repo")
            })?;
            resolve_github_package(owner, repo)?
        }
        (None, Some((domain, id))) => resolve_nexus_package(&domain, id)?,
        _ =>
        {
            return Err(usage_error(
                "storefront resolve needs exactly one of --github owner/repo or --nexus domain mod-id",
            ));
        }
    };
    if json
    {
        print_json_report(&resolution)?;
        return Ok(());
    }
    println!(
        "{} {} {}",
        resolution.provider, resolution.name, resolution.version
    );
    if let Some(url) = &resolution.page_url
    {
        println!("page: {url}");
    }
    if let Some(url) = &resolution.download_url
    {
        println!("download: {url}");
    }
    println!(
        "manual handoff required: {}",
        if resolution.manual { "yes" } else { "no" }
    );
    for asset in &resolution.assets
    {
        println!(
            "  {}{}{}",
            asset.name,
            asset
                .size
                .map(|size| format!(" ({size} bytes)"))
                .unwrap_or_default(),
            asset
                .sha256
                .as_deref()
                .map(|sha| format!(" {sha}"))
                .unwrap_or_default()
        );
    }
    for note in &resolution.notes
    {
        println!("  {note}");
    }
    return Ok(());
}
