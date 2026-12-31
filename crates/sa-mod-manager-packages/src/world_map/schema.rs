//! The `world-map.toml` schema (G9), strictly parsed with no game knowledge.

use crate::prelude::*;
use super::drawing::DrawingSource;
use super::satellite::SatelliteSource;
use super::explored::{ExploredSchema, ExploredSpec, parse_explored};
use super::live::{LiveProgram, LiveSchema};
use super::icons::{IconsSchema, IconsSpec, parse_icons};
use super::record_items::IdsOf;
use super::roads::Speeds;
use super::territories::{TerritoriesSchema, TerritorySpec, parse_territories};
use super::useful_places::{UsefulPlacesSchema, UsefulPlacesSpec, parse_useful_places};
use super::{ChosenBy, MarkerPosition, NamedArea};

/// Where the map image comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageSource
{
    /// A picture of the user's own; none until they supply it.
    OwnerFile(Option<PathBuf>),
    Codec
    {
        codec: String,
        grid: Option<[usize; 2]>,
        name: Option<String>,
    },
}

/// One world-to-image calibration pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibrationPoint
{
    pub world: [f64; 2],
    pub pixel: [f64; 2],
}

/// The declared world-to-image transform parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformSpec
{
    pub bounds: Option<([f64; 2], [f64; 2])>,
    pub image_y_down: bool,
    pub calibration: Vec<CalibrationPoint>,
}

impl TransformSpec
{
    pub fn is_calibrated(&self) -> bool
    {
        return self.calibration.len() >= 2 || self.bounds.is_some();
    }

    pub fn uncalibrated_reason(&self) -> Option<&'static str>
    {
        if self.is_calibrated()
        {
            return None;
        }
        return Some("no world bounds or calibration pairs are supplied for this package");
    }
}

/// One marker layer bound to a progress category.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerSpec
{
    pub category: String,
    pub positions: PositionSource,
    pub ids: IdsOf,
    /// A position also stands for every item whose id is its own, a dash and a
    /// number.
    pub is_shared: bool,
    /// What tells which of its numbered places an item is at.
    pub chosen_by: Option<ChosenBy>,
}

/// Where the places of a layer's items come from.
#[derive(Clone, Debug, PartialEq)]
pub enum PositionSource
{
    /// The installed game's files, read by this codec.
    Codec(String),
    /// The user's own map file.
    Own(Vec<MarkerPosition>),
    /// The category is listed with its items and no place, with the reason the
    /// package gives. The user's own map file can still give it places.
    NoPositions(String),
}

/// Where the names of the game world's districts come from.
#[derive(Clone, Debug, PartialEq)]
pub enum AreaSource
{
    /// The installed game's files, read by this codec.
    Codec(String),
    /// The user's own map file.
    Own(Vec<NamedArea>),
}

/// A city, a county or a borough, by the names of the districts it is made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionSpec
{
    pub name: String,
    pub districts: BTreeSet<String>,
}

/// Where a save says a character of the player is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerSpec
{
    /// The character, in a game with more than one.
    pub name: Option<String>,
    pub at: PlayerAt,
    /// The save fields with the place of the house this character lives in, which
    /// stands for them while the save does not say where they are.
    pub home: Option<[String; 2]>,
    pub inside: Option<DoorSpec>,
    /// The save field that says who is played, and its value for this character.
    pub played: Option<(String, i64)>,
}

/// The door a player who saved indoors came in by. The inside of a house can
/// lie anywhere in the game's world, so the map shows the door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoorSpec
{
    /// The save field with the door's number; a save made outdoors has none.
    pub field: String,
    /// The codec whose positions are the doors, in the order of their numbers.
    pub codec: String,
}

/// What a save says about where the player goes on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerAt
{
    /// The save fields with the place on the map's two axes.
    Position([String; 2]),
    /// The checklist item, such as a safe house, that a record stands for: the
    /// element of `array` whose number is in the field `index`.
    Item { category: String, array: String, index: String },
}

/// A part of the world that is closed to the player, always or up to an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedSpec
{
    pub name: String,
    /// The codec whose areas of the name `area` are its outlines. Without one it
    /// is a district or a region of the map itself.
    pub codec: Option<String>,
    pub area: String,
    /// The checklist items, by category and id, that close it and open it.
    pub after: Option<(String, String)>,
    pub until: Option<(String, String)>,
    pub stars: u8,
    /// The roads into it are barred, whether or not it is known where.
    pub is_barred: bool,
    /// What else happens there.
    pub effect: Option<String>,
    /// Only a save whose checklist has this category has the area.
    pub only_with: Option<String>,
    /// The codec whose positions are the barriers on the roads.
    pub barriers: Option<String>,
    pub note: Option<String>,
}

impl ClosedSpec
{
    /// Every category of the checklist that it names.
    pub fn categories(&self) -> impl Iterator<Item = &String>
    {
        return self.after.iter().chain(&self.until).map(|(category, _)| return category).chain(&self.only_with);
    }
}

/// How the ways between places are found and how long they take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoutesSpec
{
    /// A unit of the game's world is a metre. A package that tells a speed says
    /// so with it.
    pub is_in_metres: bool,
    /// What an aircraft flies in a second.
    pub air_speed: Option<f64>,
    pub roads: Option<RoadsSpec>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoadsSpec
{
    pub codec: String,
    pub speeds: Speeds,
}

/// Validated world-map data for one package.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldMapLayout
{
    pub image: ImageSource,
    /// The same map as shapes, for a game that has it so.
    pub drawing: Option<DrawingSource>,
    /// The world itself, for a game whose world can be painted from above.
    pub satellite: Option<SatelliteSource>,
    pub transform: TransformSpec,
    pub layers: Vec<LayerSpec>,
    /// Places that are no items but serve some.
    pub useful_places: Vec<UsefulPlacesSpec>,
    /// One character for each checklist category that stands for it on the map.
    pub symbols: BTreeMap<String, String>,
    /// The game's own marks. What has none keeps its symbol.
    pub icons: Option<IconsSpec>,
    pub areas: Option<AreaSource>,
    /// What the areas themselves do not say of the regions they are in.
    pub regions: Vec<RegionSpec>,
    pub players: Vec<PlayerSpec>,
    pub closed: Vec<ClosedSpec>,
    pub territories: Option<TerritorySpec>,
    pub explored: Option<ExploredSpec>,
    /// Where each known version of the game holds the player while it runs.
    pub live: Vec<LiveProgram>,
    pub routes: RoutesSpec,
    /// What this map lacks and why, in sentences for the user: the package's
    /// own `no_markers`, and what loading the map on this install found.
    pub notes: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldMapFile
{
    /// Why the package has no marker layer. Required without one.
    no_markers: Option<String>,
    image: ImageSchema,
    transform: TransformSchema,
    #[serde(default, rename = "layer")]
    layers: Vec<LayerSchema>,
    #[serde(default)]
    places: Vec<UsefulPlacesSchema>,
    #[serde(default)]
    symbols: BTreeMap<String, String>,
    icons: Option<IconsSchema>,
    areas: Option<AreasSchema>,
    #[serde(default, rename = "region")]
    regions: Vec<RegionSchema>,
    #[serde(default, rename = "player")]
    players: Vec<PlayerSchema>,
    #[serde(default)]
    closed: Vec<ClosedSchema>,
    territories: Option<TerritoriesSchema>,
    explored: Option<ExploredSchema>,
    #[serde(default)]
    live: Vec<LiveSchema>,
    #[serde(default)]
    routes: RoutesSchema,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClosedSchema
{
    name: String,
    area: ClosedAreaSchema,
    after: Option<String>,
    until: Option<String>,
    #[serde(default)]
    stars: u8,
    #[serde(default)]
    barred: bool,
    effect: Option<String>,
    only_with: Option<String>,
    barriers: Option<CodecSchema>,
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClosedAreaSchema
{
    codec: Option<String>,
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoutesSchema
{
    unit: Option<String>,
    air_speed: Option<f64>,
    roads: Option<CodecSchema>,
    speeds: Option<SpeedsSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SpeedsSchema
{
    highway: f64,
    street: f64,
    lane: f64,
    off_road: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AreasSchema
{
    source: CodecSchema,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionSchema
{
    name: String,
    districts: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CodecSchema
{
    codec: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerSchema
{
    name: Option<String>,
    position: Option<[String; 2]>,
    home: Option<[String; 2]>,
    item: Option<PlayerItemSchema>,
    inside: Option<PlayerDoorSchema>,
    played: Option<PlayedSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayedSchema
{
    field: String,
    equals: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerDoorSchema
{
    field: String,
    position: CodecSchema,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerItemSchema
{
    category: String,
    array: String,
    index: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageSchema
{
    source: ImageSourceSchema,
    drawing: Option<DrawingSchema>,
    satellite: Option<CodecSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawingSchema
{
    codec: String,
    #[serde(default)]
    keep: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageSourceSchema
{
    codec: Option<String>,
    grid: Option<[usize; 2]>,
    name: Option<String>,
    owner_file: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TransformSchema
{
    world_min: Option<[f64; 2]>,
    world_max: Option<[f64; 2]>,
    image_y_down: bool,
    #[serde(default)]
    calibration: Vec<CalibrationSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CalibrationSchema
{
    world: [f64; 2],
    pixel: [f64; 2],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerSchema
{
    category: String,
    position: Option<PositionSchema>,
    /// Why the items of the category have no place: the category is listed with its
    /// items, and not drawn, until a map file of the user's own gives it places.
    no_positions: Option<String>,
    #[serde(default)]
    shared: bool,
    chosen_by: Option<ChosenBySchema>,
}

/// `chosen_by`: the word `step`, or the fields of the save that hold the numbers.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ChosenBySchema
{
    Named(String),
    Fields(ChosenByFields),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChosenByFields
{
    place: String,
    end: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PositionSchema
{
    codec: Option<String>,
    #[serde(default)]
    ids: IdsOf,
}

pub fn parse_world_map(text: &str) -> Result<WorldMapLayout, AppError>
{
    let parsed: WorldMapFile = toml::from_str(text)
        .map_err(|err| AppError::Usage(format!("invalid world-map.toml: {err}")))?;
    let image = parse_image_source(&parsed.image.source)?;
    let transform = parse_transform(&parsed.transform)?;
    let drawing = parsed.image.drawing.map(|drawing| return parse_drawing(drawing, &transform)).transpose()?;
    let satellite = parsed.image.satellite.map(|satellite| return parse_satellite(satellite, &transform)).transpose()?;
    let mut layers = Vec::with_capacity(parsed.layers.len());
    let mut categories = BTreeSet::new();
    for schema in &parsed.layers
    {
        if schema.category.is_empty()
        {
            return Err(AppError::Usage(
                "world-map.toml layer has an empty category".to_string(),
            ));
        }
        if !categories.insert(schema.category.as_str())
        {
            return Err(AppError::Usage(format!(
                "world-map.toml duplicate layer category `{}`",
                schema.category
            )));
        }
        let positions = match (&schema.position, &schema.no_positions)
        {
            (Some(position), None) =>
            {
                let Some(codec) = position.codec.as_deref() else
                {
                    return Err(AppError::Usage(format!(
                        "world-map.toml layer `{}` position needs `codec`",
                        schema.category
                    )));
                };
                if codec.is_empty()
                {
                    return Err(AppError::Usage(format!(
                        "world-map.toml layer `{}` position codec is empty",
                        schema.category
                    )));
                }
                PositionSource::Codec(codec.to_string())
            }
            (None, Some(reason)) if !reason.trim().is_empty() => PositionSource::NoPositions(reason.trim().to_string()),
            (None, Some(_)) =>
            {
                return Err(AppError::Usage(format!(
                    "world-map.toml layer `{}` has an empty `no_positions`",
                    schema.category
                )));
            }
            (Some(_), Some(_)) =>
            {
                return Err(AppError::Usage(format!(
                    "world-map.toml layer `{}` has both `position` and `no_positions`; it needs one of them",
                    schema.category
                )));
            }
            (None, None) =>
            {
                return Err(AppError::Usage(format!(
                    "world-map.toml layer `{}` needs either `position` with a `codec` or `no_positions`",
                    schema.category
                )));
            }
        };
        let ids = schema.position.as_ref().map_or_default(|position| return position.ids);
        layers.push(LayerSpec {
            category: schema.category.clone(),
            positions,
            ids,
            is_shared: schema.shared,
            chosen_by: schema.chosen_by.as_ref().map(|chosen| return parse_chosen_by(&schema.category, chosen)).transpose()?,
        });
    }
    let has_places = layers.iter().any(|layer| return !matches!(layer.positions, PositionSource::NoPositions(_)));
    let notes = parse_no_markers(parsed.no_markers, !has_places)?;
    let world = transform.bounds;
    let explored = parsed.explored.map(|explored| return parse_explored(explored, world));
    return Ok(WorldMapLayout {
        image,
        drawing,
        satellite,
        transform,
        layers,
        useful_places: parsed.places.into_iter().map(parse_useful_places).collect::<Result<_, _>>()?,
        symbols: parse_symbols(parsed.symbols)?,
        icons: parsed.icons.map(parse_icons).transpose()?,
        areas: parsed.areas.map(parse_areas).transpose()?,
        regions: parse_regions(parsed.regions)?,
        players: parse_players(parsed.players)?,
        closed: parsed.closed.into_iter().map(parse_closed).collect::<Result<_, _>>()?,
        territories: parsed.territories.map(parse_territories).transpose()?,
        explored: explored.transpose()?,
        live: parsed.live.iter().map(LiveProgram::parse).collect::<Result<_, _>>()?,
        routes: parse_routes(parsed.routes)?,
        notes,
    });
}

fn parse_chosen_by(category: &str, schema: &ChosenBySchema) -> Result<ChosenBy, AppError>
{
    let wrong = |reason: &str| return AppError::Usage(format!("world-map.toml layer `{category}` {reason}"));
    return match schema
    {
        ChosenBySchema::Named(name) if name == "step" => Ok(ChosenBy::Step),
        ChosenBySchema::Named(name) => Err(wrong(&format!("cannot be `chosen_by` `{name}`, only by `step` or by fields of the save"))),
        ChosenBySchema::Fields(fields) if fields.place.is_empty() || fields.end.as_ref().is_some_and(String::is_empty) =>
        {
            Err(wrong("is `chosen_by` a field without a name"))
        }
        ChosenBySchema::Fields(fields) => Ok(ChosenBy::Fields { place: fields.place.clone(), end: fields.end.clone() }),
    };
}

/// The most wanted stars a game gives.
const MOST_STARS: u8 = 6;

fn parse_closed(schema: ClosedSchema) -> Result<ClosedSpec, AppError>
{
    let wrong = |reason: &str| return AppError::Usage(format!("world-map.toml closed area `{}` {reason}", schema.name));
    if schema.name.trim().is_empty() || schema.area.codec.as_ref().is_some_and(String::is_empty) || schema.area.name.is_empty()
    {
        return Err(wrong("needs a `name`, and an `area` with the `name` that the map or its `codec` gives it"));
    }
    let barriers = schema.barriers.as_ref().map(|barriers| return barriers.codec.clone());
    let is_barred = schema.barred || barriers.is_some();
    let effect = schema.effect.filter(|effect| return !effect.trim().is_empty());
    if schema.stars > MOST_STARS || (schema.stars == 0 && !is_barred && effect.is_none())
    {
        return Err(wrong(&format!("needs 1 to {MOST_STARS} `stars`, or `barred`, `barriers` or an `effect`")));
    }
    let item = |field: &str, item: &Option<String>| {
        return match item.as_deref().map(|item| return item.split_once('/'))
        {
            None => Ok(None),
            Some(Some((category, item))) if !category.is_empty() && !item.is_empty() => Ok(Some((category.to_string(), item.to_string()))),
            Some(_) => Err(wrong(&format!("needs an `{field}` such as `category/item`"))),
        };
    };
    let (after, until) = (item("after", &schema.after)?, item("until", &schema.until)?);
    return Ok(ClosedSpec {
        name: schema.name,
        codec: schema.area.codec,
        area: schema.area.name,
        after,
        until,
        stars: schema.stars,
        is_barred,
        effect,
        only_with: schema.only_with,
        barriers,
        note: schema.note,
    });
}

/// The unit lengths can be told in.
const METRE: &str = "metre";

/// Metres in a second for one kilometre in an hour.
const METRES_A_SECOND: f64 = 1.0 / 3.6;

fn parse_routes(schema: RoutesSchema) -> Result<RoutesSpec, AppError>
{
    let speed = |name: &str, speed: f64| {
        return if speed.is_finite() && speed > 0.0
        {
            Ok(speed * METRES_A_SECOND)
        }
        else
        {
            Err(AppError::Usage(format!("world-map.toml routes: the speed `{name}` must be above 0 kilometres an hour")))
        };
    };
    let roads = match (schema.roads, schema.speeds)
    {
        (None, None) => None,
        (Some(roads), Some(speeds)) if !roads.codec.is_empty() => Some(RoadsSpec {
            codec: roads.codec,
            speeds: Speeds {
                highway: speed("highway", speeds.highway)?,
                street: speed("street", speeds.street)?,
                lane: speed("lane", speeds.lane)?,
                off_road: speed("off_road", speeds.off_road)?,
            },
        }),
        _ =>
        {
            return Err(AppError::Usage(
                "world-map.toml routes: `roads` with a `codec` and `speeds` belong together".to_string(),
            ));
        }
    };
    if let Some(unit) = schema.unit.as_deref().filter(|unit| return *unit != METRE)
    {
        return Err(AppError::Usage(format!("world-map.toml routes: the `unit` of the world can be `{METRE}`, not `{unit}`")));
    }
    let air_speed = schema.air_speed.map(|air| return speed("air_speed", air)).transpose()?;
    let is_in_metres = schema.unit.is_some() || air_speed.is_some() || roads.is_some();
    return Ok(RoutesSpec { is_in_metres, air_speed, roads });
}

/// A symbol is drawn inside a small badge, so it is one character.
fn parse_symbols(symbols: BTreeMap<String, String>) -> Result<BTreeMap<String, String>, AppError>
{
    let wrong = symbols.iter().find(|(_, symbol)| return symbol.trim().chars().count() != 1);
    if let Some((category, symbol)) = wrong
    {
        return Err(AppError::Usage(format!(
            "world-map.toml symbol of `{category}` is `{symbol}`; it needs exactly one character"
        )));
    }
    return Ok(symbols);
}

fn parse_areas(schema: AreasSchema) -> Result<AreaSource, AppError>
{
    if schema.source.codec.is_empty()
    {
        return Err(AppError::Usage("world-map.toml areas codec is empty".to_string()));
    }
    return Ok(AreaSource::Codec(schema.source.codec));
}

/// A region is there once, and a district is in one region.
fn parse_regions(schemas: Vec<RegionSchema>) -> Result<Vec<RegionSpec>, AppError>
{
    let mut names = BTreeSet::new();
    let mut taken = BTreeSet::new();
    let mut regions = Vec::with_capacity(schemas.len());
    for schema in schemas
    {
        let wrong = |reason: &str| return AppError::Usage(format!("world-map.toml region `{}` {reason}", schema.name));
        if schema.name.trim().is_empty() || !names.insert(schema.name.clone())
        {
            return Err(wrong("needs a name of its own"));
        }
        if schema.districts.is_empty() || schema.districts.iter().any(|district| return district.trim().is_empty())
        {
            return Err(wrong("needs the names of its districts"));
        }
        if let Some(twice) = schema.districts.iter().find(|district| return !taken.insert((*district).clone()))
        {
            return Err(wrong(&format!("has the district `{twice}`, which is listed before")));
        }
        regions.push(RegionSpec { name: schema.name, districts: schema.districts.into_iter().collect() });
    }
    return Ok(regions);
}

/// Several characters must be told apart by name; a lone one needs none.
fn parse_players(schemas: Vec<PlayerSchema>) -> Result<Vec<PlayerSpec>, AppError>
{
    let is_alone = schemas.len() == 1;
    let mut names = BTreeSet::new();
    let mut players = Vec::with_capacity(schemas.len());
    for schema in schemas
    {
        let at = match (schema.position, schema.item)
        {
            (Some(position), None) if !position.iter().any(String::is_empty) => PlayerAt::Position(position),
            (None, Some(PlayerItemSchema { category, array, index }))
                if ![&category, &array, &index].iter().any(|name| return name.is_empty()) =>
            {
                PlayerAt::Item { category, array, index }
            }
            _ =>
            {
                return Err(AppError::Usage(
                    "world-map.toml player needs either `position`, two save fields, or `item` with `category`, \
                     `array` and `index`"
                        .to_string(),
                ));
            }
        };
        let name = schema.name.filter(|name| return !name.trim().is_empty());
        if !is_alone && !name.clone().is_some_and(|name| return names.insert(name))
        {
            return Err(AppError::Usage("world-map.toml players need a `name` each, all different".to_string()));
        }
        let inside = schema.inside.map(|door| return DoorSpec { field: door.field, codec: door.position.codec });
        if inside.as_ref().is_some_and(|door| return door.field.is_empty() || door.codec.is_empty())
        {
            return Err(AppError::Usage("world-map.toml player `inside` needs a `field` and a `position` codec".to_string()));
        }
        let played = schema.played.map(|played| return (played.field, played.equals));
        if played.as_ref().is_some_and(|(field, _)| return field.is_empty())
        {
            return Err(AppError::Usage("world-map.toml player `played` needs a `field` and what it `equals`".to_string()));
        }
        players.push(PlayerSpec { name, at, home: schema.home, inside, played });
    }
    return Ok(players);
}

/// A map without marker layers must say why, so the reader is never left with
/// an empty map and no reason.
fn parse_no_markers(reason: Option<String>, without_layers: bool) -> Result<Vec<String>, AppError>
{
    return match (reason, without_layers)
    {
        (Some(reason), true) if !reason.trim().is_empty() =>
        {
            Ok(vec![format!("No markers: {reason}")])
        }
        (None, false) => Ok(Vec::new()),
        (Some(_), false) => Err(AppError::Usage(
            "world-map.toml has marker layers and `no_markers`; it needs one or the other"
                .to_string(),
        )),
        (_, true) => Err(AppError::Usage(
            "world-map.toml has no layer with positions and does not say why; add `no_markers`"
                .to_string(),
        )),
    };
}

/// The shapes lie on the picture as the package says, so it has to say it.
fn parse_drawing(schema: DrawingSchema, transform: &TransformSpec) -> Result<DrawingSource, AppError>
{
    if schema.codec.is_empty()
    {
        return Err(AppError::Usage("world-map.toml drawing codec is empty".to_string()));
    }
    if !transform.is_calibrated()
    {
        return Err(AppError::Usage("world-map.toml has a `drawing`, which needs the bounds or the pairs of `[transform]`".to_string()));
    }
    return Ok(DrawingSource { codec: schema.codec, transform: transform.clone(), is_kept: schema.keep });
}

/// The world lies under the picture as the package says, so it has to say it.
fn parse_satellite(schema: CodecSchema, transform: &TransformSpec) -> Result<SatelliteSource, AppError>
{
    if schema.codec.is_empty()
    {
        return Err(AppError::Usage("world-map.toml satellite codec is empty".to_string()));
    }
    if !transform.is_calibrated()
    {
        return Err(AppError::Usage("world-map.toml has a `satellite`, which needs the bounds or the pairs of `[transform]`".to_string()));
    }
    return Ok(SatelliteSource { codec: schema.codec, transform: transform.clone() });
}

fn parse_image_source(schema: &ImageSourceSchema) -> Result<ImageSource, AppError>
{
    match (&schema.codec, schema.grid, &schema.name, schema.owner_file)
    {
        (None, None, None, Some(true)) => return Ok(ImageSource::OwnerFile(None)),
        (None, _, _, Some(false)) =>
        {
            return Err(AppError::Usage(
                "world-map.toml image `owner_file` must be true".to_string(),
            ));
        }
        (Some(codec), grid, name, None) =>
        {
            if codec.is_empty()
            {
                return Err(AppError::Usage(
                    "world-map.toml image codec is empty".to_string(),
                ));
            }
            if grid.is_some() && name.is_some()
            {
                return Err(AppError::Usage(
                    "world-map.toml image source cannot set both `grid` and `name`".to_string(),
                ));
            }
            if let Some([columns, rows]) = grid
            {
                if columns == 0 || rows == 0
                {
                    return Err(AppError::Usage(
                        "world-map.toml image grid dimensions must be positive".to_string(),
                    ));
                }
            }
            if let Some(name) = name
            {
                if name.is_empty()
                {
                    return Err(AppError::Usage(
                        "world-map.toml image `name` is empty".to_string(),
                    ));
                }
            }
            return Ok(ImageSource::Codec {
                codec: codec.clone(),
                grid,
                name: name.clone(),
            });
        }
        _ =>
        {
            return Err(AppError::Usage(
                "world-map.toml image source needs exactly one of `codec` or `owner_file = true`"
                    .to_string(),
            ));
        }
    }
}

fn parse_transform(schema: &TransformSchema) -> Result<TransformSpec, AppError>
{
    let bounds = match (schema.world_min, schema.world_max)
    {
        (None, None) => None,
        (Some(minimum), Some(maximum)) =>
        {
            for axis in 0..2
            {
                let low = minimum.get(axis).copied().unwrap_or(0.0);
                let high = maximum.get(axis).copied().unwrap_or(0.0);
                if low.total_cmp(&high) != std::cmp::Ordering::Less
                {
                    return Err(AppError::Usage(
                        "world-map.toml transform world_min must be below world_max on both axes"
                            .to_string(),
                    ));
                }
            }
            Some((minimum, maximum))
        }
        _ =>
        {
            return Err(AppError::Usage(
                "world-map.toml transform needs both `world_min` and `world_max` or neither"
                    .to_string(),
            ));
        }
    };
    if schema.calibration.len() == 1
    {
        return Err(AppError::Usage(
            "world-map.toml transform calibration needs zero or at least two pairs".to_string(),
        ));
    }
    let calibration = schema
        .calibration
        .iter()
        .map(|pair| CalibrationPoint {
            world: pair.world,
            pixel: pair.pixel,
        })
        .collect();
    return Ok(TransformSpec {
        bounds,
        image_y_down: schema.image_y_down,
        calibration,
    });
}
