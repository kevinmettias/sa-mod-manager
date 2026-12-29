//! The city of Saints Row 2 as shapes, seen from above. The game's own map is a picture
//! of 2048 by 2048 pixels, in which a street is three pixels wide. The city itself is
//! made of triangles that have every kerb and every roof, so the map can be drawn from
//! those, in the colours of the picture.
//!
//! The city is kept in a hundred and some parts, each a pair of files. One request
//! reads one of them, since all of them together are close to a gigabyte.

mod model;
mod own_map;
mod reader;
mod sea;
mod surface;
#[cfg(test)]
mod tests;
mod world;

use sa_mod_manager_map_drawing::{Corner, MapDrawing};

use self::model::{CityModel, Object, Piece};
use self::own_map::{OwnMap, mixed};
pub(super) use self::sea::SEA_LEVEL;
use self::sea::{LAST_DEPTH, parts_at_the_water, rounded, under_water};
use self::surface::{ObjectKind, Surface};
use super::peg::HEADER_FORMAT;
use super::vpp::{EffectiveFiles, FilePlace, FileSource};
use crate::volition_texture::{PixelFormat, read_gekv_header};

pub use self::world::{WORLD_CODEC, city_shapes, city_textures, city_world, world_identity};

pub const CITY_CODEC: &str = "saints-row-2.city-shapes";

/// What is smaller than this is not made out on the map from as close as one can get,
/// in the game's metres.
const FINEST: f32 = 0.25;

/// The texture of the game's own map.
const MAP_TEXTURE: &str = "ui_map_world_city";
const PART_NAME: &str = "sr2_chunk";
/// How the names of all files begin that the map is drawn from.
const DRAWN_FROM: [&str; 2] = [PART_NAME, MAP_TEXTURE];
const MODEL_FILE: &str = "chunk_pc";
const CORNER_FILE: &str = "g_chunk_pc";

/// An object that is smaller on both sides is not drawn, in metres: a bottle, a sign.
const LEAST_OBJECT: f32 = 2.0;
/// The least ground a triangle covers, in square metres.
const LEAST_AREA: f32 = 0.06;
/// The least share of a triangle that looks up. The others are walls.
const LEAST_UP: f32 = 0.02;
/// One that looks up less than this is a wall that leans.
const LEANING_UP: f32 = 0.4;
const WALL_SHARE: f32 = 0.7;

/// Where the light comes from: the upper left of the map, where the first coordinate
/// grows to the left.
const LIGHT: [f32; 3] = [0.42, 0.80, -0.42];
/// The light is as strong as in one of so many steps, so that neighbours are alike.
const LIGHT_STEPS: f32 = 32.0;

/// How much of its ground's own colour a meadow has.
const GROUND_SHARE: f32 = 0.55;
/// A shape that covers less than this has no colour of its own on the picture, in
/// square metres; its edges would be all there is of it.
const LEAST_COLORED: f32 = 40.0;
/// In how many places at most a shape is looked at for its colour.
const MOST_SAMPLES: usize = 64;
/// The three channels together. What is darker is the street beside the shape.
const LEAST_LIGHT: f32 = 150.0;

/// One part of the city, and how many there are.
#[derive(Clone, Debug, PartialEq)]
pub struct CityPart
{
    /// Its triangles with their heights, in the game's coordinates.
    pub drawing: MapDrawing,
    /// How small a thing is still made out, where some of its triangles cover others.
    pub finest: Option<f32>,
    pub parts: usize,
}

/// Read a part of the city: the sea around it comes first, and then the largest.
///
/// # Errors
///
/// When the game has no city, or one of the files is not in the form that is known.
pub fn city_part<S: FileSource>(source: &S, part: usize) -> Result<CityPart, String>
{
    let files = EffectiveFiles::find_beginning(source, &DRAWN_FROM, is_drawn_from)?;
    let mut names: Vec<(&FilePlace, &str)> = files
        .places()
        .iter()
        .filter_map(|(name, place)| {
            let stem = name.strip_suffix(CORNER_FILE)?;
            return files.places().contains_key(&format!("{stem}{MODEL_FILE}")).then_some((place, stem));
        })
        .collect();
    names.sort_by_key(|(place, stem)| return (std::cmp::Reverse(place.length), *stem));
    let parts = names.len().saturating_add(1);
    if names.is_empty() || part >= parts
    {
        return Err(format!("the city has {} parts and no part {part}", names.len()));
    }
    let header = files.read(&format!("{MAP_TEXTURE}.peg_pc"))?;
    let texture = read_gekv_header(&header, MAP_TEXTURE, &HEADER_FORMAT).map_err(|reason| return reason.to_string())?;
    let pixels = files.read(&format!("{MAP_TEXTURE}.g_peg_pc"))?;
    let side = usize::try_from(texture.width).unwrap_or_default();
    let map = (texture.pixel_format == PixelFormat::Dxt1 && texture.width == texture.height).then(|| return OwnMap::read(&pixels, side)).flatten();
    let map = map.ok_or_else(|| return format!("`{MAP_TEXTURE}` is not in the format of the game's own map"))?;
    let Some((_, stem)) = part.checked_sub(1).and_then(|part| return names.get(part)) else
    {
        return Ok(CityPart { drawing: sea::sea(map), finest: None, parts });
    };
    let name = format!("{stem}{MODEL_FILE}");
    let file = files.read(&name)?;
    let model = CityModel::read(&file).map_err(|reason| return format!("`{name}`: {reason}"))?;
    let corners = files.read(&format!("{stem}{CORNER_FILE}"))?;
    let mut drawer = Drawer { map: &map, drawing: MapDrawing::default() };
    drawer.draw(&model, &corners);
    return Ok(CityPart { drawing: drawer.drawing, finest: Some(FINEST), parts });
}

/// What changes when the files of the city do: where each is, and how long. Their bytes
/// are close to a gigabyte, and reading them takes as long as drawing them.
///
/// # Errors
///
/// When an archive of the game cannot be read.
pub fn city_identity<S: FileSource>(source: &S) -> Result<String, String>
{
    return identity_of(source, &DRAWN_FROM, is_drawn_from);
}

/// Where each of the files is, how long it is, and the bytes of those that lie loose.
fn identity_of<S: FileSource>(source: &S, beginnings: &[&str], is_wanted: impl Fn(&str) -> bool) -> Result<String, String>
{
    let files = EffectiveFiles::find_beginning(source, beginnings, is_wanted)?;
    let mut text = String::new();
    for (name, place) in files.places()
    {
        // Those that lie loose over the archives are small and few.
        let loose = source.read_loose(name).transpose()?.map(|bytes| return sa_mod_manager_content_identity::sha256_bytes(&bytes));
        text.push_str(&format!("{name} {} {} {} {}\n", place.archive, place.offset, place.length, loose.unwrap_or_default()));
    }
    return Ok(sa_mod_manager_content_identity::sha256_bytes(text.as_bytes()));
}

/// Whether the map is made out of a file of this name.
fn is_drawn_from(name: &str) -> bool
{
    let is_the_texture = name.strip_prefix(MAP_TEXTURE).is_some_and(|ending| return ending == ".peg_pc" || ending == ".g_peg_pc");
    return is_the_texture || is_of_the_city(name);
}

/// Whether a file is one of the pair of a part.
fn is_of_the_city(name: &str) -> bool
{
    return part_file(name).is_some_and(|(_, ending)| return ending == MODEL_FILE || ending == CORNER_FILE);
}

/// The number of a part and the ending of its file. A part has variants beside it, with
/// longer names, which are none: what a mission changes in it, and rooms behind doors.
fn part_file(name: &str) -> Option<(&str, &str)>
{
    let (number, ending) = name.strip_prefix(PART_NAME)?.split_once('.')?;
    return (number.len() == 3 && number.bytes().all(|digit| return digit.is_ascii_digit())).then_some((number, ending));
}

struct Drawer<'part>
{
    map: &'part OwnMap<'part>,
    drawing: MapDrawing,
}

/// A triangle that is seen from above.
struct Face
{
    corners: [[f32; 3]; 3],
    /// How much ground it covers, twice.
    twice_the_area: f32,
    /// Where it looks, one long.
    normal: [f32; 3],
}

impl Drawer<'_>
{
    fn draw(&mut self, model: &CityModel<'_>, corners: &[u8])
    {
        let surfaces: Vec<Option<Surface>> = model.textures.iter().map(|name| return Surface::of_texture(name)).collect();
        for object in &model.objects
        {
            let Some(kind) = ObjectKind::of(object.name).filter(|_| return is_large(object)) else
            {
                continue;
            };
            for piece in model.pieces(object)
            {
                let surface = model.texture_of(piece).and_then(|texture| return surfaces.get(texture).copied().flatten());
                if let Some(surface) = surface
                {
                    let faces = faces_of(model, object, piece, corners);
                    self.draw_faces(surface.on(&kind), &faces);
                }
            }
        }
    }

    fn draw_faces(&mut self, surface: Surface, faces: &[Face])
    {
        let own = if surface.takes_own_color() { self.own_color(faces) } else { None };
        let color = own.unwrap_or_else(|| return surface.color());
        for face in faces
        {
            let light = face.light(surface);
            let map = self.map;
            let color_at = |place: [f32; 2]| {
                let color = if surface.is_ground() { mixed(color, map.ground_color(place), GROUND_SHARE) } else { color };
                return color.map(|channel| return channel * light);
            };
            let [first, second, third] = face.corners;
            let is_in_the_sea = face.corners.iter().any(|corner| return corner[1] < SEA_LEVEL) && self.map.is_near_sea(face.middle(), 1);
            if !is_in_the_sea
            {
                self.add(&[first, second, third], |[x, _, z]| return color_at([x, z]));
                continue;
            }
            let [above, below] = parts_at_the_water(face.corners);
            self.add(&above, |[x, _, z]| return color_at([x, z]));
            if below.iter().any(|corner| return corner[1] > SEA_LEVEL - LAST_DEPTH)
            {
                self.add(&below, |[x, height, z]| return under_water(color_at([x, z]), map.sea_color([x, z]), SEA_LEVEL - height));
            }
        }
    }

    /// Add a shape with its corners in their order.
    fn add(&mut self, corners: &[[f32; 3]], color: impl Fn([f32; 3]) -> [f32; 3])
    {
        let first = u32::try_from(self.drawing.corners.len()).unwrap_or(u32::MAX);
        for corner in corners
        {
            let [x, height, z] = *corner;
            self.drawing.corners.push(Corner { place: [x, z], color: rounded(color(*corner)) });
            self.drawing.heights.push(height);
        }
        for after in 2..u32::try_from(corners.len()).unwrap_or_default()
        {
            let last = first.saturating_add(after);
            self.drawing.triangles.push([first, last.saturating_sub(1), last]);
        }
    }

    /// The colour of a shape on the game's own map: the middle one of those at its
    /// triangles, a large one counting for more.
    fn own_color(&self, faces: &[Face]) -> Option<[f32; 3]>
    {
        let whole = faces.iter().map(|face| return face.twice_the_area).sum::<f32>();
        if whole < 2.0 * LEAST_COLORED
        {
            return None;
        }
        let every = faces.len().div_ceil(MOST_SAMPLES).max(1);
        // The large ones come in any case, or a roof with a fence would look like that.
        let is_looked_at = |index: usize, face: &Face| return index.is_multiple_of(every) || face.twice_the_area * 16.0 > whole;
        let looked_at = faces.iter().enumerate().filter(|(index, face)| return is_looked_at(*index, face));
        let mut seen: Vec<([f32; 3], f32)> = looked_at.map(|(_, face)| return (self.map.color(face.middle()).map(f32::from), face.twice_the_area)).collect();
        let half = seen.iter().map(|(_, area)| return *area).sum::<f32>() / 2.0;
        let mut middle = |channel: usize| {
            let of = |color: &[f32; 3]| return color.get(channel).copied().unwrap_or_default();
            seen.sort_by(|(one, _), (other, _)| return of(one).total_cmp(&of(other)));
            let mut sum = 0.0;
            let found = seen.iter().find(|(_, area)| {
                sum += area;
                return sum >= half;
            });
            return found.map_or(0.0, |(color, _)| return of(color));
        };
        let color = [middle(0), middle(1), middle(2)];
        return (color.iter().sum::<f32>() > LEAST_LIGHT && !own_map::is_sea(color)).then_some(color);
    }
}

fn is_large(object: &Object<'_>) -> bool
{
    let [width, _, depth] = [0, 1, 2].map(|axis: usize| {
        let (least, greatest) = (object.least.get(axis), object.greatest.get(axis));
        return greatest.zip(least).map_or(0.0, |(greatest, least)| return greatest - least);
    });
    return width.max(depth) >= LEAST_OBJECT;
}

/// The triangles of a piece that are seen from above.
fn faces_of(model: &CityModel<'_>, object: &Object<'_>, piece: &Piece, corners: &[u8]) -> Vec<Face>
{
    let mut faces = Vec::new();
    let Some(strip) = model.strip(object, piece, corners) else
    {
        return faces;
    };
    let mut before: [Option<[f32; 3]>; 2] = [None, None];
    for corner in strip
    {
        let [first, second] = before;
        if let (Some(first), Some(second), Some(third)) = (first, second, corner)
        {
            faces.extend(Face::of([first, second, third]));
        }
        before = [second, corner];
    }
    return faces;
}

impl Face
{
    /// None for a triangle that is not seen from above.
    fn of(corners: [[f32; 3]; 3]) -> Option<Self>
    {
        let [first, second, third] = corners;
        let to = |corner: [f32; 3]| return [corner[0] - first[0], corner[1] - first[1], corner[2] - first[2]];
        let ([ax, ay, az], [bx, by, bz]) = (to(second), to(third));
        let up = az * bx - ax * bz;
        let twice_the_area = up.abs();
        if twice_the_area.is_nan() || twice_the_area < 2.0 * LEAST_AREA
        {
            return None;
        }
        // The game has both sides of most things, so the one below looks up as well.
        let normal = [ay * bz - az * by, up, ax * by - ay * bx].map(|part| return part * up.signum());
        let length = normal.iter().map(|part| return part * part).sum::<f32>().sqrt();
        let normal = normal.map(|part| return part / length);
        return (normal[1] >= LEAST_UP).then_some(Self { corners, twice_the_area, normal });
    }

    fn middle(&self) -> [f32; 2]
    {
        let [first, second, third] = self.corners;
        return [(first[0] + second[0] + third[0]) / 3.0, (first[2] + second[2] + third[2]) / 3.0];
    }

    /// How light it is, where 1 is a surface that lies flat.
    fn light(&self, surface: Surface) -> f32
    {
        let light = self.normal.iter().zip(LIGHT).map(|(part, light)| return part * light).sum::<f32>();
        let relief = (1.0 + (light - LIGHT[1]) * surface.relief()).clamp(0.5, 1.35);
        let light = if surface == Surface::Building && self.normal[1] < LEANING_UP { relief * WALL_SHARE } else { relief };
        return (light * LIGHT_STEPS).round() / LIGHT_STEPS;
    }
}
