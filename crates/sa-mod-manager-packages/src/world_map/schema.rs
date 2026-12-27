//! The `world-map.toml` schema (G9), strictly parsed with no game knowledge.

use crate::prelude::*;
use super::{MarkerPosition, NamedArea};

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
    /// A position also stands for every item whose id is its own, a dash and a
    /// number.
    pub is_shared: bool,
}

/// Where the places of a layer's items come from.
#[derive(Clone, Debug, PartialEq)]
pub enum PositionSource
{
    /// The installed game's files, read by this codec.
    Codec(String),
    /// The user's own map file.
    Own(Vec<MarkerPosition>),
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

/// Where a save says a character of the player is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerSpec
{
    /// The character, in a game with more than one.
    pub name: Option<String>,
    pub at: PlayerAt,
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

/// Validated world-map data for one package.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldMapLayout
{
    pub image: ImageSource,
    pub transform: TransformSpec,
    pub layers: Vec<LayerSpec>,
    /// One character for each checklist category that stands for it on the map.
    pub symbols: BTreeMap<String, String>,
    pub areas: Option<AreaSource>,
    pub players: Vec<PlayerSpec>,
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
    symbols: BTreeMap<String, String>,
    areas: Option<AreasSchema>,
    #[serde(default, rename = "player")]
    players: Vec<PlayerSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AreasSchema
{
    source: CodecSchema,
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
    position: PositionSchema,
    #[serde(default)]
    shared: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PositionSchema
{
    codec: Option<String>,
}

pub fn parse_world_map(text: &str) -> Result<WorldMapLayout, AppError>
{
    let parsed: WorldMapFile = toml::from_str(text)
        .map_err(|err| AppError::Usage(format!("invalid world-map.toml: {err}")))?;
    let image = parse_image_source(&parsed.image.source)?;
    let transform = parse_transform(&parsed.transform)?;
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
        let Some(codec) = schema.position.codec.as_deref() else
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
        layers.push(LayerSpec {
            category: schema.category.clone(),
            positions: PositionSource::Codec(codec.to_string()),
            is_shared: schema.shared,
        });
    }
    let notes = parse_no_markers(parsed.no_markers, layers.is_empty())?;
    return Ok(WorldMapLayout {
        image,
        transform,
        layers,
        symbols: parse_symbols(parsed.symbols)?,
        areas: parsed.areas.map(parse_areas).transpose()?,
        players: parse_players(parsed.players)?,
        notes,
    });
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
        players.push(PlayerSpec { name, at, inside, played });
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
            "world-map.toml has no marker layer and does not say why; add `no_markers`"
                .to_string(),
        )),
    };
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
