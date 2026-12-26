//! Markers for the world map: progress item state joined with codec positions.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::platform_packages;
use crate::capabilities::progress::{
    ManualMarks, ProgressLayout, ProgressReport, evaluate_progress, load_progress_for_save,
};
use crate::capabilities::save_layout::UsedPackage;
use crate::prelude::*;
use super::schema::{ImageSource, PositionSource, TransformSpec, WorldMapLayout, parse_world_map};
use super::transform::MapTransform;
use super::{MapImage, MarkerPosition};

/// The marker's state from the progress engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MarkerState
{
    Done,
    Missing,
    Unknown,
}

/// One map marker: a progress item plus its world position when known.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct MapMarker
{
    pub package: String,
    pub category: String,
    pub item_id: String,
    pub item_name: String,
    pub state: MarkerState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub world: Option<[f64; 2]>,
}

/// The whole map model for one save and package.
#[derive(Clone, Debug)]
pub(crate) struct WorldMapModel
{
    pub package: UsedPackage,
    pub layout: WorldMapLayout,
    pub progress: ProgressReport,
    pub markers: Vec<MapMarker>,
    pub image: Option<MapImage>,
    pub image_source_identity: Option<String>,
}

impl WorldMapModel
{
    /// Find one marker by package, category and item id.
    pub(crate) fn find_marker(&self, package: &str, category: &str, item: &str) -> Option<&MapMarker>
    {
        return self.markers.iter().find(|marker| {
            marker.package == package && marker.category == category && marker.item_id == item
        });
    }

    /// What the map lacks and why, in sentences for the user.
    pub(crate) fn notes(&self) -> &[String]
    {
        return &self.layout.notes;
    }

    /// Marker counts (total, done and missing) of every category on the map.
    /// A checklist category without a layer has no markers and is left out.
    pub(crate) fn category_counts(&self) -> Vec<(&str, usize, usize, usize)>
    {
        let mut counts = Vec::new();
        for category in &self.progress.categories
        {
            let mut total = 0usize;
            let mut done = 0usize;
            let mut missing = 0usize;
            for marker in &self.markers
            {
                if marker.category != category.id
                {
                    continue;
                }
                total = total.saturating_add(1);
                if marker.state == MarkerState::Done
                {
                    done = done.saturating_add(1);
                }
                else if marker.state == MarkerState::Missing
                {
                    missing = missing.saturating_add(1);
                }
            }
            if total > 0
            {
                counts.push((category.id.as_str(), total, done, missing));
            }
        }
        return counts;
    }
}

/// One world-map load request.
pub(crate) struct WorldMapLoadRequest<'a>
{
    pub path: &'a Path,
    pub game_root: &'a Path,
    pub bytes: &'a [u8],
    pub codecs: &'a CodecSet,
    pub install_root: &'a Path,
    pub marks: &'a ManualMarks,
    /// The size of the picture the caller already holds from an earlier load of
    /// this game's map. It is then not read again, and the model has none.
    pub held_picture: Option<[u32; 2]>,
}

/// Load the package world-map and progress data matching one save file.
pub(crate) fn load_world_map_model(
    request: &WorldMapLoadRequest<'_>,
) -> Result<Option<WorldMapModel>, AppError>
{
    let codecs = request.codecs;
    let install_root = request.install_root;
    let loaded = load_progress_for_save(request.path, request.bytes, codecs, install_root)?;
    let Some((annotated, progress)) = loaded else
    {
        return Ok(None);
    };
    let Some(used) = annotated.package.clone() else
    {
        return Ok(None);
    };
    let mut world_map = load_map_layout(&used.id, request.game_root)?;
    let report = evaluate_progress(&progress, &annotated, request.marks);
    let context = MarkerContext {
        package_id: &used.id,
        layout: &world_map,
        progress: &progress,
        report: &report,
        codecs,
        install_root,
    };
    let mut notes = Vec::new();
    let markers = build_markers(&context, &mut notes);
    let (image, image_source_identity) = if request.held_picture.is_some()
    {
        (None, None)
    }
    else
    {
        load_picture(&context).unwrap_or_else(|reason| {
            notes.push(format!("No map picture: {reason}"));
            return (None, None);
        })
    };
    let size = request.held_picture.or_else(|| return image.as_ref().map(|image| return [image.width, image.height]));
    if let Some(size) = size
    {
        let user_pairs = super::calibration::load(request.game_root, size);
        apply_user_calibration(&mut world_map, &user_pairs);
        notes.extend(outside_picture(&world_map.transform, &markers, size));
    }
    world_map.notes.extend(notes);
    return Ok(Some(WorldMapModel {
        package: used,
        layout: world_map,
        progress: report,
        markers,
        image,
        image_source_identity,
    }));
}

/// Replace the package calibration with the user's saved pairs once at least
/// two have been recorded; a single pair is not enough to fit a transform.
/// Pairs that fit none leave the package's own in place.
pub(crate) fn apply_user_calibration(
    layout: &mut super::schema::WorldMapLayout,
    user_pairs: &[super::schema::CalibrationPoint],
)
{
    if user_pairs.len() < 2
    {
        return;
    }
    match MapTransform::from_pairs(user_pairs)
    {
        Ok(_) => layout.transform.calibration = user_pairs.to_vec(),
        Err(reason) => layout.notes.push(format!("The markers you placed were not used: {reason}")),
    }
}

/// The map data of the loaded package `package_id`, with the user's own map
/// file for the game folder on top.
pub(crate) fn load_map_layout(package_id: &str, game_root: &Path) -> Result<WorldMapLayout, AppError>
{
    let mut layout = package_world_map(package_id)?;
    super::own_files::apply_own_files(game_root, &mut layout);
    return Ok(layout);
}

/// The map data of the loaded package `package_id`.
fn package_world_map(package_id: &str) -> Result<WorldMapLayout, AppError>
{
    let packages = platform_packages()
        .ok_or_else(|| AppError::Usage("the package folders cannot be read".to_string()))?;
    let path = packages
        .records()
        .iter()
        .find(|record| record.id == package_id)
        .map(|record| record.directory.join("world-map.toml"))
        .filter(|path| path.is_file())
        .ok_or_else(|| AppError::Usage(format!("package `{package_id}` has no world-map.toml")))?;
    let text = fs::read_to_string(&path)
        .map_err(|err| AppError::Usage(format!("read {}: {err}", path.display())))?;
    return parse_world_map(&text)
        .map_err(|err| AppError::Usage(format!("package `{package_id}`: {err}")));
}

struct MarkerContext<'a>
{
    package_id: &'a str,
    layout: &'a WorldMapLayout,
    progress: &'a ProgressLayout,
    report: &'a ProgressReport,
    codecs: &'a CodecSet,
    install_root: &'a Path,
}

/// The map picture and the identity of the files it comes from.
fn load_picture(context: &MarkerContext<'_>)
-> Result<(Option<MapImage>, Option<String>), AppError>
{
    let (codec, grid, name) = match &context.layout.image
    {
        ImageSource::Codec { codec, grid, name } => (codec, grid, name),
        ImageSource::OwnerFile(Some(path)) =>
        {
            let (image, identity) = super::own_files::load_own_picture(path)?;
            return Ok((Some(image), Some(identity)));
        }
        ImageSource::OwnerFile(None) =>
        {
            return Err(AppError::Usage(
                "this game's map needs a picture of yours in its `.sa-mod-manager\\map` folder".to_string(),
            ));
        }
    };
    let name = name.as_deref();
    let Some(image) = context.codecs.map_image(codec, context.install_root, *grid, name)? else
    {
        return Err(AppError::Usage(format!("codec `{codec}` gives none for this install")));
    };
    let identity = context.codecs.source_identity(codec, context.install_root, *grid, name)?;
    return Ok((Some(image), identity));
}

/// One marker for every checklist item that has a layer. A layer whose
/// positions cannot be read keeps its markers and adds a note with the reason.
fn build_markers(context: &MarkerContext<'_>, notes: &mut Vec<String>) -> Vec<MapMarker>
{
    let mut markers = Vec::new();
    let mut absent = Vec::new();
    for layer in &context.layout.layers
    {
        let definition = context
            .progress
            .categories
            .iter()
            .find(|category| category.id == layer.category);
        let report = context
            .report
            .categories
            .iter()
            .find(|category| category.id == layer.category);
        let (Some(definition), Some(report)) = (definition, report) else
        {
            absent.push(format!("`{}`", layer.category));
            continue;
        };
        let ids: Vec<&str> = definition.items.iter().map(|item| item.id.as_str()).collect();
        let places = match read_positions(context, &layer.positions)
        {
            Ok(positions) => place_items(&ids, &positions),
            Err(reason) => ItemPlaces::unknown(reason.to_string()),
        };
        if let Some(reason) = places.gap
        {
            notes.push(format!("{}: {reason}", definition.name));
        }
        for (index, item) in definition.items.iter().enumerate()
        {
            let state = match report.item_states.get(index).copied().flatten()
            {
                Some(true) => MarkerState::Done,
                Some(false) => MarkerState::Missing,
                None => MarkerState::Unknown,
            };
            markers.push(MapMarker {
                package: context.package_id.to_string(),
                category: layer.category.clone(),
                item_id: item.id.clone(),
                item_name: item.name.clone(),
                state,
                world: places.worlds.get(index).copied().flatten(),
            });
        }
    }
    if !absent.is_empty()
    {
        // Games that share a package and a map do not share every category.
        notes.push(format!(
            "No markers for {}: the checklist of this save has no such category",
            absent.join(", ")
        ));
    }
    return markers;
}

fn read_positions(
    context: &MarkerContext<'_>,
    source: &PositionSource,
) -> Result<Vec<MarkerPosition>, AppError>
{
    let codec = match source
    {
        PositionSource::Codec(codec) => codec,
        PositionSource::Own(places) =>
        {
            return Ok(places.iter().map(|world| return MarkerPosition { id: None, world: *world }).collect());
        }
    };
    return context
        .codecs
        .marker_positions(codec, context.install_root)?
        .ok_or_else(|| AppError::Usage(format!("codec `{codec}` gives no positions")));
}

/// The world position of every item of one category, in checklist order.
pub(super) struct ItemPlaces
{
    pub(super) worlds: Vec<Option<[f64; 2]>>,
    /// Why items have no position, when some have none.
    pub(super) gap: Option<String>,
}

impl ItemPlaces
{
    fn unknown(reason: String) -> Self
    {
        return Self {
            worlds: Vec::new(),
            gap: Some(reason),
        };
    }
}

/// How many items a note names.
const NAMED_GAPS: usize = 3;

/// Join positions to checklist items: by id when the game files name the items,
/// otherwise by order. Order says nothing when the counts differ, so then no
/// item is placed.
pub(super) fn place_items(ids: &[&str], positions: &[MarkerPosition]) -> ItemPlaces
{
    let by_id: Option<BTreeMap<&str, [f64; 2]>> = positions
        .iter()
        .map(|position| Some((position.id.as_deref()?, position.world)))
        .collect();
    let Some(by_id) = by_id else
    {
        if positions.len() != ids.len()
        {
            return ItemPlaces::unknown(format!(
                "there are {} positions for {} checklist items, so none can be matched",
                positions.len(),
                ids.len()
            ));
        }
        return ItemPlaces {
            worlds: positions.iter().map(|position| Some(position.world)).collect(),
            gap: None,
        };
    };
    let worlds: Vec<Option<[f64; 2]>> = ids.iter().map(|id| by_id.get(id).copied()).collect();
    let without: Vec<&str> = ids.iter().copied().filter(|id| !by_id.contains_key(id)).collect();
    if without.is_empty()
    {
        return ItemPlaces { worlds, gap: None };
    }
    return ItemPlaces {
        worlds,
        gap: Some(format!(
            "the game files have no position for {} of {} items ({})",
            without.len(),
            ids.len(),
            first_names(&without)
        )),
    };
}

fn first_names(names: &[&str]) -> String
{
    let mut named: Vec<&str> = names.iter().copied().take(NAMED_GAPS).collect();
    if names.len() > NAMED_GAPS
    {
        named.push("...");
    }
    return named.join(", ");
}

/// The markers whose place the picture does not show, such as islands beyond
/// the edge of the game's own map.
pub(super) fn outside_picture(
    transform: &TransformSpec,
    markers: &[MapMarker],
    [width, height]: [u32; 2],
) -> Option<String>
{
    let [width, height] = [f64::from(width), f64::from(height)];
    let transform = MapTransform::fit(transform, width, height).ok()?;
    let outside: Vec<&str> = markers
        .iter()
        .filter(|marker| {
            return marker.world.is_some_and(|world| {
                let [x, y] = transform.world_to_pixel(world);
                return !(0.0..=width).contains(&x) || !(0.0..=height).contains(&y);
            });
        })
        .map(|marker| marker.item_name.as_str())
        .collect();
    if outside.is_empty()
    {
        return None;
    }
    return Some(format!(
        "{} marker(s) lie beyond the edge of the map picture ({})",
        outside.len(),
        first_names(&outside)
    ));
}
