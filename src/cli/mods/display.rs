//! `mod display backfill|show|set`: a mod's display name and metadata overrides.

use super::{Path, AppError, usage_error, default_game_root_path, GAME_FLAG, PathBuf, GAME_FLAG_REQUIRES_PATH, backfill_display_metadata, refresh_display_metadata, DisplayRefreshOptions, print_json_report, state_directory, read_mod_config_json, read_display_meta, read_mod_meta, effective_display, set_mod_display_override, ModDisplayOverride};

/// A `mod display backfill` invocation.
pub(in crate::cli) struct DisplayBackfillRequest<'a>
{
    pub(in crate::cli) game_root: &'a Path,
    pub(in crate::cli) json: bool,
    pub(in crate::cli) network: bool,
}

/// A `mod display show` invocation.
pub(in crate::cli) struct DisplayShowRequest<'a>
{
    pub(in crate::cli) game_root: &'a Path,
    pub(in crate::cli) json: bool,
    pub(in crate::cli) id: Option<String>,
}

/// A `mod display set` invocation.
pub(in crate::cli) struct DisplaySetRequest<'a>
{
    pub(in crate::cli) game_root: &'a Path,
    pub(in crate::cli) json: bool,
    pub(in crate::cli) id: Option<String>,
    pub(in crate::cli) name: Option<String>,
    pub(in crate::cli) author: Option<String>,
    pub(in crate::cli) summary: Option<String>,
    pub(in crate::cli) description: Option<String>,
    pub(in crate::cli) thumbnail: Option<String>,
    pub(in crate::cli) clear: bool,
}

pub(in crate::cli) fn handle_mod_display_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("mod display needs show, set or backfill"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut network = false;
    let mut clear = false;
    let mut name: Option<String> = None;
    let mut author: Option<String> = None;
    let mut summary: Option<String> = None;
    let mut description: Option<String> = None;
    let mut thumbnail: Option<String> = None;
    let mut id: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--network" => network = true,
            "--clear" => clear = true,
            "--name" =>
            {
                name = Some(iter.next().ok_or_else(|| usage_error("--name needs text"))?);
            }
            "--author" =>
            {
                author = Some(iter.next().ok_or_else(|| usage_error("--author needs text"))?);
            }
            "--summary" =>
            {
                summary = Some(iter.next().ok_or_else(|| usage_error("--summary needs text"))?);
            }
            "--description" =>
            {
                description =
                    Some(iter.next().ok_or_else(|| usage_error("--description needs text"))?);
            }
            "--thumbnail" =>
            {
                thumbnail =
                    Some(iter.next().ok_or_else(|| usage_error("--thumbnail needs a path or URL"))?);
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("mod display takes one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    return match subcommand.as_str()
    {
        "backfill" => backfill_mod_display(DisplayBackfillRequest {
            game_root: &game_root,
            json,
            network,
        }),

        "show" => show_mod_display(DisplayShowRequest {
            game_root: &game_root,
            json,
            id,
        }),

        "set" => set_mod_display(DisplaySetRequest {
            game_root: &game_root,
            json,
            id,
            name,
            author,
            summary,
            description,
            thumbnail,
            clear,
        }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown mod display subcommand `{other}`; expected show, set or backfill"
            )))
        }
    };
}

/// Update every mod's display record from local package/readme metadata,
/// optionally refreshing hosted metadata for confirmed sources.
pub(in crate::cli) fn backfill_mod_display(request: DisplayBackfillRequest<'_>) -> Result<(), AppError>
{
    let game_root = request.game_root;
    let json = request.json;
    let network = request.network;
    let report = backfill_display_metadata(game_root)?;
    if network
    {
        let _ = refresh_display_metadata(
            game_root,
            None,
            DisplayRefreshOptions {
                network: true,
                require_confirmed: false,
                force: false,
            },
        );
    }
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!(
            "display metadata: {} updated, {} pruned, {} error(s)",
            report.updated,
            report.skipped,
            report.errors.len()
        );
        for error in report.errors
        {
            println!("  error: {error}");
        }
    }
    return Ok(());

}

/// Print one mod's effective display fields.
pub(in crate::cli) fn show_mod_display(request: DisplayShowRequest<'_>) -> Result<(), AppError>
{
    let game_root = request.game_root;
    let json = request.json;
    let id = request.id;
    let id = id.ok_or_else(|| usage_error("mod display show needs a mod id"))?;
    let state_root = state_directory(game_root);
    let config_path = state_root.join("mods").join(&id).join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let records = read_display_meta(&state_root);
    let meta = read_mod_meta(&state_root);
    let display =
        effective_display(&state_root, &config, records.get(&id), meta.get(&id));
    if json
    {
        print_json_report(&display)?;
    }
    else
    {
        println!("{}  [{}]", display.title, id);
        if let Some(author) = display.author.as_deref()
        {
            println!("author: {author}");
        }
        if let Some(version) = display.version.as_deref()
        {
            println!("version: {version}");
        }
        if let Some(page) = display.page_url.as_deref()
        {
            println!("page: {page}");
        }
        if let Some(summary) = display.summary.as_deref()
        {
            println!("summary: {summary}");
        }
        if let Some(description) = display.description.as_deref()
        {
            println!();
            println!("{description}");
        }
        if let Some(thumbnail) = display.thumbnail_path.as_deref()
        {
            println!();
            println!("thumbnail: {}", thumbnail.display());
        }
    }
    return Ok(());

}

/// Write manual display overrides for one mod.
pub(in crate::cli) fn set_mod_display(request: DisplaySetRequest<'_>) -> Result<(), AppError>
{
    let game_root = request.game_root;
    let json = request.json;
    let id = request.id;
    let name = request.name;
    let author = request.author;
    let summary = request.summary;
    let description = request.description;
    let thumbnail = request.thumbnail;
    let clear = request.clear;
    let id = id.ok_or_else(|| usage_error("mod display set needs a mod id"))?;
    set_mod_display_override(
        game_root,
        &id,
        ModDisplayOverride {
            display_name: name.as_deref(),
            author: author.as_deref(),
            summary: summary.as_deref(),
            description: description.as_deref(),
            thumbnail: thumbnail.as_deref(),
            clear,
        },
    )?;
    if json
    {
        print_json_report(&serde_json::json!({
            "mod": id,
            "updated": true,
            "cleared": clear,
        }))?;
    }
    else
    {
        println!("display metadata updated for {id}");
    }
    return Ok(());

}
