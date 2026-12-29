//! Running a package's module, with its answers in the engines' own types.

use crate::package_store::ExternalPluginSpec;
use crate::world_map::roads::{Road, RoadKind};
use crate::world_map::{MapImage, MarkerPosition, NamedArea};
use crate::prelude::AppError;
use sa_mod_manager_plugin_host as host;

pub(super) fn failure(error: host::PluginError) -> AppError
{
    return AppError::Usage(error.to_string());
}

pub(super) fn picture(image: host::MapImage) -> MapImage
{
    return MapImage { width: image.width, height: image.height, rgba: image.rgba };
}

pub(super) fn places(positions: Vec<host::MarkerPosition>) -> Vec<MarkerPosition>
{
    return positions
        .into_iter()
        .map(|position| {
            return MarkerPosition {
                id: position.id,
                world: position.world,
                height: position.height,
                end: position.end,
                number: position.choice,
                name: position.name,
                note: position.note,
            };
        })
        .collect();
}

pub(super) fn districts(areas: Vec<host::NamedArea>) -> Vec<NamedArea>
{
    return areas
        .into_iter()
        .map(|area| return NamedArea { name: area.name, region: area.region, outline: area.outline })
        .collect();
}

pub(super) fn roads(roads: Vec<host::Road>) -> Vec<Road>
{
    let kind = |kind: host::RoadKind| {
        return match kind
        {
            host::RoadKind::Highway => RoadKind::Highway,
            host::RoadKind::Street => RoadKind::Street,
            host::RoadKind::Lane => RoadKind::Lane,
        };
    };
    return roads
        .into_iter()
        .map(|road| return Road { ends: road.ends, kind: kind(road.kind), is_one_way: road.one_way, line: road.line })
        .collect();
}

pub(super) fn invoke_plugin(
    plugin: &ExternalPluginSpec,
    folder: host::ReadableFolder<'_>,
    operation: &str,
    payload: &serde_json::Value,
) -> Result<serde_json::Value, AppError>
{
    return host::invoke_plugin_in(
        plugin.id.as_str(),
        &plugin.module_path,
        &plugin.contract,
        folder,
        operation,
        &crate::published_names::with_first_request_names(payload),
    )
    .map_err(failure);
}
