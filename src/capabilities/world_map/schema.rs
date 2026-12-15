//! The `world-map.toml` schema (G9), strictly parsed with no game knowledge.

use crate::prelude::*;

/// Where the map image comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImageSource
{
    OwnerFile,
    Codec
    {
        codec: String,
        grid: Option<[usize; 2]>,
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
    pub world_min: [f64; 2],
    pub world_max: [f64; 2],
    pub image_y_down: bool,
    pub calibration: Vec<CalibrationPoint>,
}

/// One marker layer bound to a progress category.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayerSpec
{
    pub category: String,
    pub position_codec: String,
}

/// Validated world-map data for one package.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WorldMapLayout
{
    pub image: ImageSource,
    pub transform: TransformSpec,
    pub layers: Vec<LayerSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldMapFile
{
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
    owner_file: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TransformSchema
{
    world_min: [f64; 2],
    world_max: [f64; 2],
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
            position_codec: codec.to_string(),
        });
    }
    return Ok(WorldMapLayout {
        image,
        transform,
        layers,
    });
}

fn parse_image_source(schema: &ImageSourceSchema) -> Result<ImageSource, AppError>
{
    match (&schema.codec, schema.grid, schema.owner_file)
    {
        (None, None, Some(true)) => return Ok(ImageSource::OwnerFile),
        (None, _, Some(false)) =>
        {
            return Err(AppError::Usage(
                "world-map.toml image `owner_file` must be true".to_string(),
            ));
        }
        (Some(codec), grid, None) =>
        {
            if codec.is_empty()
            {
                return Err(AppError::Usage(
                    "world-map.toml image codec is empty".to_string(),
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
            return Ok(ImageSource::Codec {
                codec: codec.clone(),
                grid,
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
    for axis in 0..2
    {
        let minimum = schema.world_min.get(axis).copied().unwrap_or(0.0);
        let maximum = schema.world_max.get(axis).copied().unwrap_or(0.0);
        if minimum.total_cmp(&maximum) != std::cmp::Ordering::Less
        {
            return Err(AppError::Usage(
                "world-map.toml transform world_min must be below world_max on both axes"
                    .to_string(),
            ));
        }
    }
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
        world_min: schema.world_min,
        world_max: schema.world_max,
        image_y_down: schema.image_y_down,
        calibration,
    });
}
