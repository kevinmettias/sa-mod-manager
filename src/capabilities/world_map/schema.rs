//! The `world-map.toml` schema (G9), strictly parsed with no game knowledge.

use crate::prelude::*;
use super::MarkerPosition;

/// Where the map image comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImageSource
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
pub(crate) struct CalibrationPoint
{
    pub world: [f64; 2],
    pub pixel: [f64; 2],
}

/// The declared world-to-image transform parameters.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TransformSpec
{
    pub bounds: Option<([f64; 2], [f64; 2])>,
    pub image_y_down: bool,
    pub calibration: Vec<CalibrationPoint>,
}

impl TransformSpec
{
    pub(crate) fn is_calibrated(&self) -> bool
    {
        return self.calibration.len() >= 2 || self.bounds.is_some();
    }

    pub(crate) fn uncalibrated_reason(&self) -> Option<&'static str>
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
pub(crate) struct LayerSpec
{
    pub category: String,
    pub positions: PositionSource,
    /// A position also stands for every item whose id is its own, a dash and a
    /// number.
    pub is_shared: bool,
}

/// Where the places of a layer's items come from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PositionSource
{
    /// The installed game's files, read by this codec.
    Codec(String),
    /// The user's own map file.
    Own(Vec<MarkerPosition>),
}

/// Validated world-map data for one package.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WorldMapLayout
{
    pub image: ImageSource,
    pub transform: TransformSpec,
    pub layers: Vec<LayerSpec>,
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

pub(crate) fn parse_world_map(text: &str) -> Result<WorldMapLayout, AppError>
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
        notes,
    });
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
