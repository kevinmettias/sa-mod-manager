
fn handle_storefront_fetch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut github: Option<String> = None;
    let mut nexus: Option<(String, u64)> = None;
    let mut asset_name: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--asset" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--asset requires a name"));
                };
                asset_name = Some(value);
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--github" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--github requires owner/repo"));
                };
                github = Some(value);
            }
            "--nexus" => nexus = Some(parse_nexus_flag(&mut iter)?),
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let output = output.ok_or_else(|| {
        usage_error("storefront fetch needs --output <file>")
    })?;
    let report = match (github, nexus)
    {
        (Some(repository), None) =>
        {
            let (owner, repo) = repository.split_once('/').ok_or_else(|| {
                usage_error("--github needs owner/repo")
            })?;
            fetch_github_asset(owner, repo, asset_name.as_deref(), &output)?
        }
        (None, Some((domain, id))) =>
        {
            if asset_name.is_some()
            {
                return Err(usage_error(
                    "Nexus fetch selects the main file; --asset is not used",
                ));
            }
            fetch_nexus_asset(&domain, id, &output)?
        }
        _ =>
        {
            return Err(usage_error(
                "storefront fetch needs exactly one of --github owner/repo or --nexus domain mod-id",
            ));
        }
    };
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "downloaded {} from {} to {} ({} bytes, {}{})",
        report.asset,
        report.provider,
        report.output,
        report.bytes,
        report.sha256,
        report
            .verified
            .map(|verified| if verified { ", verified" } else { "" })
            .unwrap_or_default()
    );
    println!("review and import it through the normal package path");
    return Ok(());
}

fn handle_storefront_resolve_command(arguments: Vec<String>) -> Result<(), AppError>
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
                return Err(AppError::Usage(format!(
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

fn handle_storefront_catalog_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut query: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--query" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--query requires text"));
                };
                query = Some(value.to_ascii_lowercase());
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let catalog = read_storefront_catalog(&game_root)?;
    let entries = catalog
        .entries
        .iter()
        .filter(|entry| {
            query.as_deref().is_none_or(|query| {
                entry.name.to_ascii_lowercase().contains(query)
                    || entry
                        .description
                        .as_deref()
                        .is_some_and(|description| {
                            description.to_ascii_lowercase().contains(query)
                        })
            })
        })
        .collect::<Vec<_>>();
    if json
    {
        print_json_report(&serde_json::json!({
            "version": catalog.version,
            "updated_unix": catalog.updated_unix,
            "entries": entries,
        }))?;
        return Ok(());
    }
    println!(
        "storefront catalog: {} of {} entr(ies)",
        entries.len(),
        catalog.entries.len()
    );
    for entry in entries
    {
        println!("  {:<8} {:<40} {}", entry.provider, entry.name, entry.url);
    }
    return Ok(());
}

fn handle_storefront_search_command(arguments: Vec<String>) -> Result<(), AppError>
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
                return Err(AppError::Usage(format!(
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

fn handle_storefront_install_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut source: Option<PathBuf> = None;
    let mut package_id: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut no_profile = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--no-profile" => no_profile = true,
            "--profile" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--profile requires a name"));
                };
                profile = Some(safe_name(&value));
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if source.is_none()
                {
                    source = Some(PathBuf::from(other));
                }
                else if package_id.is_none()
                {
                    package_id = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "storefront install takes a source directory and one package id",
                    ));
                }
            }
        }
    }
    let source = source.ok_or_else(|| {
        usage_error("storefront install needs a source directory")
    })?;
    let package_id = package_id.ok_or_else(|| {
        usage_error("storefront install needs a package id")
    })?;
    let profile = if no_profile
    {
        None
    }
    else
    {
        Some(profile.unwrap_or_else(|| read_active_profile(&game_root)))
    };
    let report = install_storefront_package(
        &game_root,
        &source,
        &package_id,
        profile.as_deref(),
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "installed {} from {}{}",
        report.package_id,
        report.path,
        report
            .profile
            .as_deref()
            .map(|profile| format!(" into profile `{profile}`"))
            .unwrap_or_default()
    );
    return Ok(());
}
