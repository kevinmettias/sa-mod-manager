//! `map`: the world map model, category counts and the `--marker` deep link.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::progress::ManualMarks;
use crate::capabilities::world_map::{
    MapMarker, MarkerState, WorldMapModel, load_world_map_model,
};
use crate::prelude::{AppError, Path, PathBuf, fs};
use super::progress::default_save_path;
use super::{default_game_root_path, print_json_report, usage_error};

struct MapArguments
{
    save: Option<PathBuf>,
    marker: Option<String>,
    search: Option<String>,
    only_missing: bool,
    json: bool,
}

pub(super) fn handle_map_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let arguments = parse_map_arguments(arguments)?;
    let save = match arguments.save
    {
        Some(save) => save,
        None => default_save_path()?,
    };
    let bytes = fs::read(&save)
        .map_err(|err| AppError::Usage(format!("read save file {}: {err}", save.display())))?;
    let codecs = CodecSet::new();
    let install_root = default_game_root_path();
    let codec_root = codec_game_root(&install_root);
    let marks = ManualMarks::default();
    let request = crate::capabilities::world_map::model::WorldMapLoadRequest {
        path: &save,
        bytes: &bytes,
        codecs: &codecs,
        install_root: &codec_root,
        marks: &marks,
    };
    let Some(model) = load_world_map_model(&request)?
    else
    {
        return Err(AppError::Usage(format!(
            "no loaded package save layout matches {}",
            save.display()
        )));
    };
    if let Some(spec) = &arguments.marker
    {
        return print_marker_link(&model, spec, arguments.json);
    }
    let filtered = filtered_markers(&model, arguments.search.as_deref(), arguments.only_missing);
    if arguments.json
    {
        let counts: Vec<serde_json::Value> = model
            .category_counts()
            .into_iter()
            .map(|(category, total, done, missing)| {
                serde_json::json!({
                    "category": category,
                    "total": total,
                    "done": done,
                    "missing": missing,
                })
            })
            .collect();
        let markers_json: Vec<&MapMarker> = filtered;
        let image = model.image.as_ref().map(|image| {
            serde_json::json!({
                "width": image.width,
                "height": image.height,
            })
        });
        print_json_report(&serde_json::json!({
            "package": model.package,
            "calibrated": model.layout.transform.is_calibrated(),
            "uncalibrated_reason": model.layout.transform.uncalibrated_reason(),
            "image": image,
            "categories": counts,
            "markers": markers_json,
        }))?;
        return Ok(());
    }
    println!(
        "package: {} {} {}",
        model.package.id, model.package.version, model.package.content_identity
    );
    if let Some(image) = &model.image
    {
        println!("image: {}x{}", image.width, image.height);
    }
    if let Some(reason) = model.layout.transform.uncalibrated_reason()
    {
        println!("uncalibrated: {reason}");
    }
    for (category, total, done, missing) in model.category_counts()
    {
        println!("{category}: {total} marker(s), {done} done, {missing} missing");
    }
    for marker in filtered
    {
        let position = match marker.world
        {
            Some([x, y]) => format!(" [{x:.1}, {y:.1}]"),
            None => String::new(),
        };
        println!(
            "  {}:{}:{} {} ({}){}",
            marker.package,
            marker.category,
            marker.item_id,
            marker.item_name,
            marker_state_name(marker.state),
            position
        );
    }
    return Ok(());
}

fn parse_map_arguments(arguments: Vec<String>) -> Result<MapArguments, AppError>
{
    let mut save: Option<PathBuf> = None;
    let mut marker: Option<String> = None;
    let mut search: Option<String> = None;
    let mut only_missing = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--only-missing" => only_missing = true,
            "--marker" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--marker requires <package>:<category>:<item>"));
                };
                marker = Some(value);
            }
            "--search" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--search requires text"));
                };
                search = Some(value);
            }
            "--save" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--save requires a save file"));
                };
                save = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if save.is_some()
                {
                    return Err(usage_error("map takes at most one save file"));
                }
                save = Some(PathBuf::from(other));
            }
        }
    }
    return Ok(MapArguments {
        save,
        marker,
        search,
        only_missing,
        json,
    });
}

fn filtered_markers<'a>(
    model: &'a WorldMapModel,
    search: Option<&str>,
    only_missing: bool,
) -> Vec<&'a MapMarker>
{
    let needle = search.map_or_else(String::new, str::to_ascii_lowercase);
    return model
        .markers
        .iter()
        .filter(|marker| {
            if only_missing && marker.state != MarkerState::Missing
            {
                return false;
            }
            if needle.is_empty()
            {
                return true;
            }
            return marker.item_id.to_ascii_lowercase().contains(&needle)
                || marker.item_name.to_ascii_lowercase().contains(&needle)
                || marker.category.to_ascii_lowercase().contains(&needle);
        })
        .collect();
}

fn print_marker_link(model: &WorldMapModel, spec: &str, json: bool) -> Result<(), AppError>
{
    let parts: Vec<&str> = spec.split(':').collect();
    if parts.len() != 3 || parts.iter().any(|part| part.is_empty())
    {
        return Err(usage_error("--marker requires <package>:<category>:<item>"));
    }
    let (Some(package), Some(category), Some(item)) =
        (parts.first().copied(), parts.get(1).copied(), parts.get(2).copied())
    else
    {
        return Err(usage_error("--marker requires <package>:<category>:<item>"));
    };
    let Some(marker) = model.find_marker(package, category, item) else
    {
        return Err(AppError::Usage(format!(
            "marker `{spec}` was not found in package `{}`",
            model.package.id
        )));
    };
    if json
    {
        print_json_report(marker)?;
        return Ok(());
    }
    println!("marker: {}:{}:{}", marker.package, marker.category, marker.item_id);
    println!("name: {}", marker.item_name);
    println!("state: {}", marker_state_name(marker.state));
    match marker.world
    {
        Some([x, y]) => println!("world: {x:.3}, {y:.3}"),
        None => println!("world: (position unavailable)"),
    }
    return Ok(());
}

fn marker_state_name(state: MarkerState) -> &'static str
{
    return match state
    {
        MarkerState::Done => "done",
        MarkerState::Missing => "missing",
        MarkerState::Unknown => "unknown",
    };
}

fn codec_game_root(install_root: &Path) -> PathBuf
{
    if crate::settings::default_game_root_source() == "cli-install"
    {
        return install_root.to_path_buf();
    }
    return crate::workspace::active_environment_root(install_root);
}
