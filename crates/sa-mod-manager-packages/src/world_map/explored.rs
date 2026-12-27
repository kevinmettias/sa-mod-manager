//! Which squares of the map the player has been to. A game that hides the rest
//! of its own map keeps a grid of them in the save.

use crate::prelude::*;
use crate::save_layout::annotated::AnnotatedLayout;

/// Where the save has the grid. The columns lie from west to east, one after the
/// other, and each is written from north to south.
#[derive(Clone, Debug, PartialEq)]
pub struct ExploredSpec
{
    pub array: String,
    pub field: String,
    pub columns: usize,
    pub rows: usize,
    /// The south-western and the north-eastern corner of the grid: those of the
    /// game's own world, whatever a picture of the user's shows of it.
    pub world: ([f64; 2], [f64; 2]),
}

/// The squares of one save, over the whole world of the map.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Explored
{
    pub columns: usize,
    pub rows: usize,
    /// One for each square, in the order of the save.
    pub seen: Vec<bool>,
    /// The south-western and the north-eastern corner of the grid.
    pub world_min: [f64; 2],
    pub world_max: [f64; 2],
}

impl Explored
{
    pub fn seen_count(&self) -> usize
    {
        return self.seen.iter().filter(|is_seen| return **is_seen).count();
    }

    /// Whether the player has been to a square; nothing outside of the grid.
    pub fn is_seen(&self, column: usize, row: usize) -> Option<bool>
    {
        if column >= self.columns || row >= self.rows
        {
            return None;
        }
        return self.seen.get(column.checked_mul(self.rows)?.checked_add(row)?).copied();
    }

    /// The place in the world of a corner between squares, counted from the
    /// north-western one.
    pub fn corner(&self, column: usize, row: usize) -> [f64; 2]
    {
        // cast: allow a grid has a handful of squares on each side
        let share = |step: usize, steps: usize| return step as f64 / steps.max(1) as f64;
        let ([west, south], [east, north]) = (self.world_min, self.world_max);
        return [west + (east - west) * share(column, self.columns), north - (north - south) * share(row, self.rows)];
    }
}

/// What a save says about the grid; nothing when it has none.
pub(super) fn explored_in(spec: &ExploredSpec, annotated: &AnnotatedLayout) -> Option<Explored>
{
    let count = spec.columns.checked_mul(spec.rows)?;
    let values: BTreeMap<&str, &serde_json::Value> =
        annotated.fields.iter().map(|field| return (field.path.as_str(), &field.value)).collect();
    let seen = (0..count).map(|index| {
        let value = values.get(format!("{}[{index}].{}", spec.array, spec.field).as_str())?;
        return value.as_i64().map(|number| return number != 0);
    });
    let (world_min, world_max) = spec.world;
    return Some(Explored { columns: spec.columns, rows: spec.rows, seen: seen.collect::<Option<_>>()?, world_min, world_max });
}

/// `[explored]` as the package writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExploredSchema
{
    array: String,
    field: String,
    grid: [usize; 2],
}

/// More squares on a side than any game's grid has.
const MOST_SQUARES: usize = 256;

/// `world` is the area of the package's transform, which the grid lies over.
pub(super) fn parse_explored(schema: ExploredSchema, world: Option<([f64; 2], [f64; 2])>) -> Result<ExploredSpec, AppError>
{
    let [columns, rows] = schema.grid;
    let is_sensible = |side: usize| return (1..=MOST_SQUARES).contains(&side);
    if schema.array.is_empty() || schema.field.is_empty() || !is_sensible(columns) || !is_sensible(rows)
    {
        return Err(AppError::Usage(format!(
            "world-map.toml explored needs an `array`, its `field` and a `grid` of 1 to {MOST_SQUARES} columns and rows"
        )));
    }
    let Some(world) = world else
    {
        return Err(AppError::Usage("world-map.toml explored lies over `world_min` and `world_max` of the transform".to_string()));
    };
    return Ok(ExploredSpec { array: schema.array, field: schema.field, columns, rows, world });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_square_is_found_by_its_column_and_its_row_from_the_north()
    {
        let grid = Explored {
            columns: 3,
            rows: 2,
            seen: vec![false, true, false, false, true, false],
            world_min: [-300.0, -100.0],
            world_max: [300.0, 100.0],
        };
        assert_eq!(grid.seen_count(), 2);
        assert_eq!([grid.is_seen(0, 1), grid.is_seen(2, 0), grid.is_seen(1, 1)], [Some(true), Some(true), Some(false)]);
        assert_eq!([grid.is_seen(3, 0), grid.is_seen(0, 2)], [None, None]);
        assert_eq!([grid.corner(0, 0), grid.corner(1, 1), grid.corner(3, 2)], [[-300.0, 100.0], [-100.0, 0.0], [300.0, -100.0]]);
    }

    #[test]
    fn a_grid_needs_its_size_and_the_bounds_of_the_world()
    {
        let schema = |grid: [usize; 2]| return ExploredSchema { array: "fog".to_string(), field: "value".to_string(), grid };
        let world = Some(([-300.0, -100.0], [300.0, 100.0]));
        assert_eq!(parse_explored(schema([10, 10]), world).ok().map(|spec| return spec.world), world);
        assert!(parse_explored(schema([10, 10]), None).expect_err("no bounds").to_string().contains("world_min"));
        assert!(parse_explored(schema([0, 10]), world).expect_err("no columns").to_string().contains("grid"));
    }
}
