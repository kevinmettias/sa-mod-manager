//! The Map view's state: the loaded map, which markers are in sight, the
//! selected one, where the camera looks, and the user's calibration.

use eframe::egui;
use super::{BTreeSet, Path, PathBuf};
use super::completion_panel::{Checklist, no_package_reads, package_file};
use super::map_camera::MapCamera;
use super::map_picture::MapPicture;
use super::panel_load::PanelLoad;
use super::save_source::{SaveLabel, SaveRequest, SaveSource};
use crate::adapter_codecs::CodecSet;
use crate::capabilities::progress::{ManualMarks, ProgressLayout, ProgressReport};
use crate::capabilities::world_map::model::{WorldMapLoadRequest, apply_user_calibration};
use crate::capabilities::world_map::schema::CalibrationPoint;
use crate::capabilities::world_map::transform::MapTransform;
use crate::capabilities::world_map::{MapMarker, MarkerState, WorldMapModel, calibration, load_world_map_model};
use std::sync::Arc;

/// How close a marker opened from a link or the list is shown.
const MARKER_ZOOM: f32 = 3.0;

/// The parts of a marker link: package, category and item.
const LINK_PARTS: usize = 3;

/// A marker by what it marks. It stays the same marker when a filter hides
/// others or the save is read again, where a position in a list does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct MarkerKey
{
    pub(in crate::ui) category: String,
    pub(in crate::ui) item: String,
}

impl MarkerKey
{
    pub(in crate::ui) fn of(marker: &MapMarker) -> Self
    {
        return Self {
            category: marker.category.clone(),
            item: marker.item_id.clone(),
        };
    }

    pub(in crate::ui) fn is(&self, marker: &MapMarker) -> bool
    {
        return marker.category == self.category && marker.item_id == self.item;
    }
}

/// One loaded map. The model's image is taken out: the picture holds it.
pub(in crate::ui) struct ShownMap
{
    pub(in crate::ui) save: SaveLabel,
    pub(in crate::ui) model: WorldMapModel,
    pub(in crate::ui) picture: Option<Arc<MapPicture>>,
    transform: Option<MapTransform>,
    /// The folder the image and the positions were read from.
    files_root: PathBuf,
}

impl ShownMap
{
    /// Read the save, and the map unless `kept` already holds it: the picture
    /// and the positions come from the game's files, not from the save, and
    /// reading them takes far longer.
    fn read(request: &SaveRequest, marks: &ManualMarks, kept: Option<&Self>) -> Result<Self, String>
    {
        let files_root = crate::workspace::active_environment_root(&request.install_root);
        if let Some(kept) = kept
            && kept.files_root == files_root
        {
            let checklist = Checklist::read(request, marks)?;
            if checklist.report.package.as_ref() == Some(&kept.model.package)
            {
                return Ok(kept.with_checklist(checklist));
            }
        }
        let opened = request.read()?;
        let catalogs = crate::capabilities::PackageCatalogs::from_platform();
        let codecs = CodecSet::from_catalogs(&catalogs);
        let loaded = load_world_map_model(&WorldMapLoadRequest {
            path: &opened.label.path,
            game_root: &request.install_root,
            bytes: &opened.bytes,
            codecs: &codecs,
            install_root: &files_root,
            marks,
        });
        let mut model = match loaded
        {
            Ok(Some(model)) => model,
            Ok(None) => return Err(no_package_reads(&opened.label)),
            Err(err) => return Err(explain_missing_map(request, marks).unwrap_or_else(|| return err.to_string())),
        };
        let picture = model.image.take().as_ref().and_then(MapPicture::build).map(Arc::new);
        return Ok(Self::new(opened.label, model, picture, files_root));
    }

    fn new(
        save: SaveLabel,
        model: WorldMapModel,
        picture: Option<Arc<MapPicture>>,
        files_root: PathBuf,
    ) -> Self
    {
        let mut map = Self {
            save,
            model,
            picture,
            transform: None,
            files_root,
        };
        map.fit_transform();
        return map;
    }

    fn fit_transform(&mut self)
    {
        self.transform = self.picture.as_ref().and_then(|picture| {
            let [width, height] = picture.size();
            return MapTransform::fit(&self.model.layout.transform, side(width), side(height)).ok();
        });
    }

    /// The same map with the marker states of a newer save.
    fn with_checklist(&self, checklist: Checklist) -> Self
    {
        let mut model = self.model.clone();
        restate(&mut model.markers, &checklist.data.progress, &checklist.report);
        model.progress = checklist.report;
        return Self {
            save: checklist.save,
            model,
            picture: self.picture.clone(),
            transform: self.transform,
            files_root: self.files_root.clone(),
        };
    }

    /// Whether markers can be placed on the picture.
    pub(in crate::ui) fn can_place_markers(&self) -> bool
    {
        return self.transform.is_some();
    }

    /// Where a marker lies on the picture, 0 to 1 on both axes; `None` without
    /// a position or a transform.
    pub(in crate::ui) fn place(&self, marker: &MapMarker) -> Option<egui::Pos2>
    {
        let [x, y] = self.transform?.world_to_pixel(marker.world?);
        let [width, height] = self.picture.as_ref()?.size();
        return Some(egui::pos2(narrow(x / side(width)), narrow(y / side(height))));
    }

    /// The world position of a picture point given as 0 to 1 on both axes.
    pub(in crate::ui) fn world_at(&self, point: egui::Pos2) -> Option<[f64; 2]>
    {
        return self.transform?.pixel_to_world(self.pixel_at(point)?).ok();
    }

    /// The full-size picture's pixel at a point given as 0 to 1 on both axes.
    pub(in crate::ui) fn pixel_at(&self, point: egui::Pos2) -> Option<[f64; 2]>
    {
        let [width, height] = self.picture.as_ref()?.size();
        return Some([f64::from(point.x) * side(width), f64::from(point.y) * side(height)]);
    }

    pub(in crate::ui) fn category_name<'a>(&'a self, id: &'a str) -> &'a str
    {
        return self
            .model
            .progress
            .categories
            .iter()
            .find(|category| return category.id == id)
            .map_or(id, |category| return category.name.as_str());
    }
}

/// Give every marker its item's state in a newer report. An item the report no
/// longer lists is unknown.
fn restate(markers: &mut [MapMarker], progress: &ProgressLayout, report: &ProgressReport)
{
    for marker in markers
    {
        let position = progress
            .categories
            .iter()
            .find(|category| return category.id == marker.category)
            .and_then(|category| return category.items.iter().position(|item| return item.id == marker.item_id));
        let state = position.and_then(|index| {
            let category = report.categories.iter().find(|category| return category.id == marker.category)?;
            return category.item_states.get(index).copied().flatten();
        });
        marker.state = match state
        {
            Some(true) => MarkerState::Done,
            Some(false) => MarkerState::Missing,
            None => MarkerState::Unknown,
        };
    }
}

/// A plain sentence for a save whose package has no map; `None` when the load
/// failed for another reason.
fn explain_missing_map(request: &SaveRequest, marks: &ManualMarks) -> Option<String>
{
    let package = Checklist::read(request, marks).ok()?.report.package?;
    if package_file(&package.id, "world-map.toml").is_some()
    {
        return None;
    }
    return Some(format!(
        "There is no map for this game: its package `{}` has none. The Completion tab still \
         lists what this save has left to do.",
        package.id
    ));
}

/// A picture side as a float; sides are far below what an `f64` holds exactly.
fn side(length: usize) -> f64
{
    return u32::try_from(length).map_or(f64::from(u32::MAX), f64::from);
}

fn narrow(value: f64) -> f32
{
    // cast: allow a screen fraction needs no more precision than f32
    return value as f32;
}

#[derive(Default)]
pub(in crate::ui) struct MapPanelState
{
    pub(in crate::ui) map: Option<Arc<ShownMap>>,
    pub(in crate::ui) error: Option<String>,
    /// The last answer to something the user did on the map.
    pub(in crate::ui) notice: Option<String>,
    pub(in crate::ui) search: String,
    pub(in crate::ui) only_missing: bool,
    pub(in crate::ui) hidden_categories: BTreeSet<String>,
    pub(in crate::ui) selected: Option<MarkerKey>,
    pub(in crate::ui) camera: MapCamera,
    pub(in crate::ui) calibrating: bool,
    pub(in crate::ui) textures: super::map_textures::MapTextures,
    /// A marker to open once the map is there: `package:category:item`.
    link: Option<String>,
    load: PanelLoad<ShownMap>,
    /// The next read takes the map from the game's files again.
    from_files: bool,
}

impl MapPanelState
{
    /// Take a finished read and start the next one when the save source moved on.
    pub(in crate::ui) fn follow(
        &mut self,
        context: &egui::Context,
        source: &SaveSource,
        reading: MapReading<'_>,
    )
    {
        if let Some(result) = self.load.take_finished()
        {
            self.show(result);
        }
        let request = source.request(reading.install_root);
        let marks = reading.marks.clone();
        let kept = if self.from_files { None } else { self.map.clone() };
        let was_running = self.load.is_running();
        self.load.start_if_behind(context, source.revision(), move || {
            return ShownMap::read(&request, &marks, kept.as_deref());
        });
        if !was_running && self.load.is_running()
        {
            self.from_files = false;
        }
        self.open_link();
    }

    pub(in crate::ui) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }

    pub(in crate::ui) fn show(&mut self, result: Result<ShownMap, String>)
    {
        match result
        {
            Ok(map) =>
            {
                self.map = Some(Arc::new(map));
                self.error = None;
            }
            Err(message) =>
            {
                self.map = None;
                self.error = Some(message);
            }
        }
    }

    /// Drop everything read for the previous game.
    pub(in crate::ui) fn close_game(&mut self)
    {
        self.map = None;
        self.error = None;
        self.notice = None;
        self.search.clear();
        self.hidden_categories.clear();
        self.selected = None;
        self.camera = MapCamera::default();
        self.calibrating = false;
        self.from_files = true;
    }

    /// Read the image, the positions and the save again.
    pub(in crate::ui) fn reload_from_files(&mut self)
    {
        self.from_files = true;
        self.load.forget();
    }

    /// Read the marker states again; the map itself is kept.
    pub(in crate::ui) fn marks_changed(&mut self)
    {
        self.load.forget();
    }

    /// Whether the filters let a marker be seen.
    pub(in crate::ui) fn shows(&self, marker: &MapMarker) -> bool
    {
        if self.hidden_categories.contains(&marker.category)
            || (self.only_missing && marker.state != MarkerState::Missing)
        {
            return false;
        }
        let wanted = self.search.trim().to_lowercase();
        return wanted.is_empty()
            || marker.item_name.to_lowercase().contains(&wanted)
            || marker.item_id.to_lowercase().contains(&wanted);
    }

    pub(in crate::ui) fn selected_marker<'a>(&self, map: &'a ShownMap) -> Option<&'a MapMarker>
    {
        let key = self.selected.as_ref()?;
        return map.model.markers.iter().find(|marker| return key.is(marker));
    }

    pub(in crate::ui) fn select(&mut self, marker: &MapMarker)
    {
        self.selected = Some(MarkerKey::of(marker));
        self.notice = None;
    }

    /// Select a marker and bring it to the middle of the map.
    pub(in crate::ui) fn look_at(&mut self, map: &ShownMap, marker: &MapMarker)
    {
        self.select(marker);
        if let Some(point) = map.place(marker)
        {
            self.camera.look_at(point, MARKER_ZOOM);
        }
    }

    /// Open a marker as soon as the map is loaded.
    pub(in crate::ui) fn follow_link(&mut self, link: String)
    {
        self.link = Some(link);
    }

    fn open_link(&mut self)
    {
        let Some(map) = self.map.clone() else
        {
            return;
        };
        let Some(link) = self.link.take() else
        {
            return;
        };
        let parts: Vec<&str> = link.splitn(LINK_PARTS, ':').collect();
        let marker = match parts.as_slice()
        {
            [package, category, item] => map.model.find_marker(package, category, item),
            _ => None,
        };
        let Some(marker) = marker else
        {
            self.notice = Some(format!("This map has no marker `{link}`."));
            return;
        };
        self.search.clear();
        self.only_missing = false;
        self.hidden_categories.remove(&marker.category);
        self.look_at(&map, marker);
        self.notice = marker.world.is_none().then(|| {
            return format!("{} has no position in the game's files.", marker.item_name);
        });
    }

    /// Store where the selected marker belongs on the picture. Two pairs or
    /// more replace the package's own transform.
    pub(in crate::ui) fn add_calibration_pair(&mut self, game_root: &Path, point: egui::Pos2)
    {
        let Some(map) = self.map.clone() else
        {
            self.notice = Some("Load a map before calibrating it.".to_string());
            return;
        };
        let Some(marker) = self.selected_marker(&map) else
        {
            self.notice = Some("Pick a marker in the list first, then click where it belongs.".to_string());
            return;
        };
        let (Some(world), Some(pixel)) = (marker.world, map.pixel_at(point)) else
        {
            self.notice = Some(format!(
                "{} has no world position, so it cannot calibrate the map.",
                marker.item_name
            ));
            return;
        };
        let mut pairs = calibration::load(game_root);
        pairs.push(CalibrationPoint { world, pixel });
        if let Err(err) = calibration::store(game_root, &pairs)
        {
            self.notice = Some(err.to_string());
            return;
        }
        self.notice = Some(match pairs.len()
        {
            1 => "Saved the first pair. Pick another marker far from it to place the map.".to_string(),
            count => format!("Saved pair {count}. The map now follows your {count} pairs."),
        });
        let mut model = map.model.clone();
        apply_user_calibration(&mut model.layout, &pairs);
        self.map = Some(Arc::new(ShownMap::new(
            map.save.clone(),
            model,
            map.picture.clone(),
            map.files_root.clone(),
        )));
    }

    /// Forget the user's pairs; the package's own transform is read again.
    pub(in crate::ui) fn clear_calibration(&mut self, game_root: &Path)
    {
        self.notice = Some(match calibration::clear(game_root)
        {
            Ok(_) => "Your calibration was removed.".to_string(),
            Err(err) => err.to_string(),
        });
        self.reload_from_files();
    }
}

/// What a map read needs besides the save.
#[derive(Clone, Copy)]
pub(in crate::ui) struct MapReading<'a>
{
    pub(in crate::ui) install_root: &'a Path,
    pub(in crate::ui) marks: &'a ManualMarks,
}

#[cfg(test)]
pub(in crate::ui) mod tests;
