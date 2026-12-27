//! `storefront search`: search GitHub or Nexus Mods for external package candidates, within the list limit.

use super::{AppError, default_game_root_path, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, search_nexus_packages, search_github_packages, save_external_catalog, print_json_report};

pub(in crate::cli) const DEFAULT_LIST_LIMIT: usize = 10;

pub(in crate::cli) fn handle_storefront_search_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut query: Option<String> = None;
    let mut limit = DEFAULT_LIST_LIMIT;
    let mut nexus_domain: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut save = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--save" => save = true,
            "--game" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            "--nexus" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--nexus requires a game domain"));
                };
                nexus_domain = Some(value);
            }
            "--limit" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--limit requires a count"));
                };
                limit = value
                    .parse::<usize>()
                    .map_err(|err| usage_error(&format!("--limit requires a positive integer: {err}")))?;
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if query.is_some()
                {
                    return Err(usage_error(
                        "storefront search takes one query",
                    ));
                }
                query = Some(other.to_string());
            }
        }
    }
    let query = query.ok_or_else(|| usage_error("storefront search needs a query"))?;
    let entries = if let Some(domain) = nexus_domain.as_deref()
    {
        search_nexus_packages(domain, &query, limit)?
    }
    else
    {
        search_github_packages(&query, limit)?
    };
    if save
    {
        save_external_catalog(&game_root, &entries)?;
    }
    if json
    {
        print_json_report(&serde_json::json!({
            "query": query,
            "provider": nexus_domain.as_deref().map(|domain| format!("nexus:{domain}")).unwrap_or_else(|| "github".to_string()),
            "entries": entries,
        }))?;
        return Ok(());
    }
    println!(
        "{} results for `{query}`: {} (external candidates; not verified installable)",
        nexus_domain.as_deref().map(|domain| format!("nexus:{domain}")).unwrap_or_else(|| "github".to_string()),
        entries.len()
    );
    for entry in &entries
    {
        println!(
            "  {:<40} {}",
            entry.name, entry.url
        );
        if let Some(description) = &entry.description
        {
            println!("    {description}");
        }
        if let Some(version) = &entry.version
        {
            println!("    version: {version}");
        }
        if let Some(author) = &entry.author
        {
            println!("    author: {author}");
        }
        if entry.downloads > 0
        {
            println!("    downloads: {}", entry.downloads);
        }
        if entry.stars > 0
        {
            println!("    stars: {}", entry.stars);
        }
        if let Some(license) = &entry.license
        {
            println!("    license: {license}");
        }
    }
    if save
    {
        println!("saved to the storefront catalog");
    }
    return Ok(());
}
