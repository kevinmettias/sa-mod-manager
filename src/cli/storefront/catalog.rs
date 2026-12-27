//! `storefront catalog`: the persisted external discoveries.

use super::{AppError, default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PathBuf, read_storefront_catalog, print_json_report};

pub(in crate::cli) fn handle_storefront_catalog_command(arguments: Vec<String>) -> Result<(), AppError>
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
                return Err(AppError::CommandLine(format!(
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
