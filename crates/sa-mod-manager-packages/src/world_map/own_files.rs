//! A user's own map files: `<game>/.sa-mod-manager/map/map.toml`, with the
//! picture it names beside it. They supply what the installed game cannot, a
//! sharper picture or the places of items, and stay on the user's PC: they are
//! never package data. A folder without a file takes the places from the one of
//! another install of the same game, when the package has none.

use std::path::Component;

use crate::prelude::*;
use super::{MapImage, MarkerPosition, NamedArea};
use super::record_items::IdsOf;
use super::schema::{AreaSource, ImageSource, LayerSpec, PositionSource, WorldMapLayout};
use super::useful_places::UsefulPlace;

/// The longest side of a picture that is loaded: 256 MiB of pixels when square.
const LONGEST_SIDE: u32 = 8192;

/// The corners an area needs at least.
const LEAST_CORNERS: usize = 3;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnMapFile
{
    picture: Option<OwnPicture>,
    #[serde(default, rename = "layer")]
    layers: Vec<OwnLayer>,
    #[serde(default, rename = "area")]
    areas: Vec<OwnArea>,
    #[serde(default)]
    places: Vec<OwnPlaces>,
}

/// Places that are no items of the checklist, such as weapons that lie there again and
/// again: those that the package has under this name.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnPlaces
{
    name: String,
    spots: Vec<OwnSpot>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnSpot
{
    at: [f64; 2],
    name: Option<String>,
    note: Option<String>,
}

impl OwnPlaces
{
    fn checked(self) -> Result<(String, Vec<UsefulPlace>), String>
    {
        if self.spots.is_empty() || self.spots.iter().flat_map(|spot| return spot.at).any(|number| return !number.is_finite())
        {
            return Err(format!("places `{}` need `spots`, each with two numbers in `at`", self.name));
        }
        let is_blank = |text: &String| return text.trim().is_empty();
        if self.spots.iter().any(|spot| return spot.name.as_ref().is_some_and(is_blank) || spot.note.as_ref().is_some_and(is_blank))
        {
            return Err(format!("places `{}` have a spot with an empty name or note", self.name));
        }
        let spots = self.spots.into_iter().map(|spot| return UsefulPlace { name: spot.name, note: spot.note, ..UsefulPlace::at(spot.at, None) });
        return Ok((self.name, spots.collect()));
    }
}

/// A named district, for a game whose files do not give them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnArea
{
    name: String,
    region: Option<String>,
    outline: Vec<[f64; 2]>,
}

impl OwnArea
{
    fn checked(self) -> Result<NamedArea, String>
    {
        let is_polygon = self.outline.len() >= LEAST_CORNERS;
        if self.name.trim().is_empty() || !is_polygon || self.outline.iter().flatten().any(|number| return !number.is_finite())
        {
            return Err(format!("area `{}` needs a name and an outline of {LEAST_CORNERS} corners or more", self.name));
        }
        if self.region.as_deref().is_some_and(|region| return region.trim().is_empty())
        {
            return Err(format!("the region of area `{}` needs a name", self.name));
        }
        return Ok(NamedArea { name: self.name, region: self.region, outline: self.outline });
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnPicture
{
    /// The name of a PNG or JPEG file in the same folder.
    file: String,
    /// The area it shows, when that is not the area of the game's own map.
    world_min: Option<[f64; 2]>,
    world_max: Option<[f64; 2]>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnLayer
{
    category: String,
    /// One place for each item of the category, in checklist order.
    positions: Option<Vec<[f64; 2]>>,
    /// Or the places of the items named here by their checklist id.
    places: Option<BTreeMap<String, [f64; 2]>>,
    /// Where each item ends, such as the landing of a jump, in the order of
    /// `positions`.
    ends: Option<Vec<[f64; 2]>>,
    /// A place also stands for every item whose id is its own, a dash and a
    /// number.
    #[serde(default)]
    shared: bool,
}

impl OwnLayer
{
    fn checked(self) -> Result<LayerSpec, String>
    {
        let category = self.category;
        let mut positions: Vec<MarkerPosition> = match (self.positions, self.places)
        {
            (Some(positions), None) =>
            {
                positions.into_iter().map(|world| return MarkerPosition { id: None, world, ..MarkerPosition::default() }).collect()
            }
            (None, Some(places)) =>
            {
                places.into_iter().map(|(id, world)| return MarkerPosition { id: Some(id), world, ..MarkerPosition::default() }).collect()
            }
            _ => return Err(format!("layer `{category}` needs either `positions` or `places`")),
        };
        if let Some(ends) = self.ends
        {
            if positions.len() != ends.len() || positions.iter().any(|position| return position.id.is_some())
            {
                return Err(format!("layer `{category}` needs one of `ends` for each of `positions`"));
            }
            for (position, end) in positions.iter_mut().zip(ends)
            {
                position.end = Some(end);
            }
        }
        let numbers = positions.iter().flat_map(|position| return position.world.into_iter().chain(position.end.into_iter().flatten()));
        if numbers.into_iter().any(|number| return !number.is_finite())
        {
            return Err(format!("layer `{category}` has a place that is no number"));
        }
        return Ok(LayerSpec { category, positions: PositionSource::Own(positions), ids: IdsOf::Items, is_shared: self.shared, chosen_by: None });
    }
}

/// Finds the other folders on this PC with the same game that have a file of the
/// given path in them.
pub type OtherInstalls<'a> = &'a dyn Fn(&Path) -> Vec<PathBuf>;

pub fn own_map_path(game_root: &Path) -> PathBuf
{
    return game_root.join(".sa-mod-manager").join("map").join("map.toml");
}

/// What is said of a layer whose category no checklist of the package has.
pub(super) fn unknown_category_note(category: &str) -> String
{
    return format!("Your own map file gives places for `{category}`, but the checklist of this game has no category with that id.");
}

/// Put the user's own picture and places in place of the package's. A file that
/// cannot be used changes nothing and leaves a note with the reason.
pub(super) fn apply_own_files(game_root: &Path, other_installs: OtherInstalls<'_>, layout: &mut WorldMapLayout)
{
    let path = own_map_path(game_root);
    let said_by_the_package = layout.notes.len();
    if path.is_file()
        && let Err(reason) = read_file(&path).and_then(|own| return apply(own, &path, layout))
    {
        layout.notes.push(format!("Your own map file {} was not used: {reason}", path.display()));
    }
    let has_places = layout.layers.iter().any(|layer| return !matches!(layer.positions, PositionSource::NoPositions(_)));
    if !has_places
    {
        let of_the_own_file = layout.notes.split_off(said_by_the_package.min(layout.notes.len()));
        borrow_places(other_installs, layout);
        layout.notes.extend(of_the_own_file);
    }
}

/// Take the places from the map file of another install, where neither the
/// package nor this folder has any. A picture stays with the folder it was made
/// for: it may show a changed world.
fn borrow_places(other_installs: OtherInstalls<'_>, layout: &mut WorldMapLayout)
{
    let Some(path) = other_installs(&own_map_path(Path::new(""))).first().map(|root| return own_map_path(root)) else
    {
        return;
    };
    let borrowed = read_file(&path).and_then(|other| {
        let has_places = !other.layers.is_empty();
        let areas = if matches!(layout.areas, Some(AreaSource::Own(_))) { Vec::new() } else { other.areas };
        return apply(OwnMapFile { picture: None, layers: other.layers, areas, places: other.places }, &path, layout).map(|()| return has_places);
    });
    match borrowed
    {
        Ok(true) => layout.notes.push(format!("The places come from the map file of your other install, {}.", path.display())),
        Ok(false) =>
        {}
        Err(reason) => layout.notes.push(format!("The map file of your other install, {}, was not used: {reason}", path.display())),
    }
}

fn read_file(path: &Path) -> Result<OwnMapFile, String>
{
    let text = fs::read_to_string(path).map_err(|err| return err.to_string())?;
    return toml::from_str(&text).map_err(|err| return err.to_string());
}

fn apply(own: OwnMapFile, path: &Path, layout: &mut WorldMapLayout) -> Result<(), String>
{
    let mut layers: Vec<LayerSpec> = Vec::new();
    for layer in own.layers
    {
        let layer = layer.checked()?;
        if layers.iter().any(|other| return other.category == layer.category)
        {
            return Err(format!("layer `{}` is there twice", layer.category));
        }
        layers.push(layer);
    }
    let places: Vec<(String, Vec<UsefulPlace>)> = own.places.into_iter().map(OwnPlaces::checked).collect::<Result<_, _>>()?;
    let areas: Vec<NamedArea> = own.areas.into_iter().map(OwnArea::checked).collect::<Result<_, _>>()?;
    let picture = own.picture.map(|picture| return checked_picture(picture, path)).transpose()?;

    if !areas.is_empty()
    {
        layout.areas = Some(AreaSource::Own(areas));
    }

    if !layers.is_empty()
    {
        // The package said why it has no markers; now there are some.
        layout.notes.clear();
    }
    let picture = picture.and_then(|(file, area)| {
        // A picture that will not load leaves the game's own in place, and the
        // places of the same file still count.
        match check_picture_header(&file)
        {
            Ok(()) => return Some((file, area)),
            Err(err) =>
            {
                layout.notes.push(format!("The map keeps the game's own picture: {err}"));
                return None;
            }
        }
    });
    if let Some((file, area)) = picture
    {
        layout.image = ImageSource::OwnerFile(Some(file));
        // They would cover it.
        layout.drawing = None;
        // Calibration pairs name pixels of the package's picture.
        layout.transform.calibration.clear();
        layout.transform.image_y_down = true;
        layout.transform.bounds = area.or(layout.transform.bounds);
        // The world seen from above lies under this picture now, if it says where it is.
        layout.satellite = layout.satellite.take().filter(|_| return layout.transform.is_calibrated());
        if let Some(satellite) = &mut layout.satellite
        {
            satellite.transform = layout.transform.clone();
        }
    }
    for own in layers
    {
        match layout.layers.iter_mut().find(|layer| return layer.category == own.category)
        {
            Some(layer) => *layer = own,
            None => layout.layers.push(own),
        }
    }
    for (name, spots) in places
    {
        match layout.useful_places.iter_mut().find(|places| return places.name == name)
        {
            Some(places) => places.own = spots,
            None => layout.notes.push(format!("Your own map file gives places called `{name}`, but the package of this game has none with that name.")),
        }
    }
    return Ok(());
}

type Area = ([f64; 2], [f64; 2]);

fn checked_picture(picture: OwnPicture, map_file: &Path) -> Result<(PathBuf, Option<Area>), String>
{
    let mut parts = Path::new(&picture.file).components();
    let (Some(Component::Normal(name)), None) = (parts.next(), parts.next()) else
    {
        return Err(format!("`{}` must be the name of a file in the same folder", picture.file));
    };
    let area = match (picture.world_min, picture.world_max)
    {
        (None, None) => None,
        (Some(min), Some(max)) if min[0] < max[0] && min[1] < max[1] => Some((min, max)),
        _ => return Err("the picture needs both `world_min` and `world_max`, the smaller first".to_string()),
    };
    return Ok((map_file.with_file_name(name), area));
}

fn picture_error(path: &Path, reason: &str) -> AppError
{
    return AppError::Usage(format!(
        "your picture {} cannot be used ({reason}); it must be a PNG or JPEG of at most {LONGEST_SIDE} pixels a side",
        path.display()
    ));
}

/// Read the size of a picture from its header, without decoding it.
fn check_picture_header(path: &Path) -> Result<(), AppError>
{
    let (width, height) = image::ImageReader::open(path)
        .and_then(image::ImageReader::with_guessed_format)
        .map_err(|err| return picture_error(path, &err.to_string()))?
        .into_dimensions()
        .map_err(|err| return picture_error(path, &err.to_string()))?;
    if width.max(height) > LONGEST_SIDE
    {
        return Err(picture_error(path, &format!("it is {width} by {height}")));
    }
    return Ok(());
}

/// Decode the user's picture. The identity is that of the file's bytes.
pub(super) fn load_own_picture(path: &Path) -> Result<(MapImage, String), AppError>
{
    let named = |reason: String| return picture_error(path, &reason);
    let bytes = fs::read(path).map_err(|err| return named(err.to_string()))?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|err| return named(err.to_string()))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(LONGEST_SIDE);
    limits.max_image_height = Some(LONGEST_SIDE);
    reader.limits(limits);
    let picture = reader
        .decode()
        .map_err(|err| return named(err.to_string()))?
        .into_rgba8();
    let image = MapImage {
        width: picture.width(),
        height: picture.height(),
        rgba: picture.into_raw(),
    };
    return Ok((image, sa_mod_manager_content_identity::sha256_bytes(&bytes)));
}

#[cfg(test)]
mod tests;
