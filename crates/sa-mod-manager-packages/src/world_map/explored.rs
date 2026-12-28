//! Where the player has been, for a game that hides the rest of its own map. The
//! save has a grid of squares over the world, or a mark for each part of the city.

use super::NamedArea;
use super::record_items::IdsOf;
use super::territories::OutlinesSchema;
use crate::prelude::*;
use crate::progress::{ProgressLayout, ProgressReport};
use crate::save_layout::annotated::AnnotatedLayout;

/// The south-western and the north-eastern corner of some ground.
type Bounds = ([f64; 2], [f64; 2]);

/// The package's word on where a save says it.
#[derive(Clone, Debug, PartialEq)]
pub enum ExploredSpec
{
    Squares(SquaresSpec),
    Parts(PartsSpec),
}

/// A grid of squares.
#[derive(Clone, Debug, PartialEq)]
pub struct SquaresSpec
{
    pub source: SquareSource,
    pub columns: usize,
    pub rows: usize,
    /// Whether the save goes along the rows from the north, each from west to
    /// east. Without it, along the columns from the west, each from north to south.
    pub is_by_rows: bool,
    /// What the grid lies over: the game's own world, whatever a picture of the
    /// user's shows of it.
    pub world: Bounds,
}

/// What of the save holds the squares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SquareSource
{
    /// A field of each element of an array; 0 is not seen yet.
    Elements
    {
        array: String, field: String
    },
    /// A field of raw bytes with one for each square, seen from this value on.
    Bytes
    {
        field: String, seen_from: u8
    },
}

/// The items of a checklist category, each a part of the city.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartsSpec
{
    pub category: String,
    /// The codec whose areas are their outlines, by the ids of the items.
    pub codec: String,
    pub ids: IdsOf,
}

impl ExploredSpec
{
    /// The codec that has to be asked for outlines.
    pub(super) fn codec(&self) -> Option<&str>
    {
        return match self
        {
            Self::Squares(_) => None,
            Self::Parts(parts) => Some(&parts.codec),
        };
    }

    /// What that codec names the outlines by.
    pub(super) fn ids(&self) -> IdsOf
    {
        return match self
        {
            Self::Squares(_) => IdsOf::Items,
            Self::Parts(parts) => parts.ids,
        };
    }

    /// The checklist category it reads.
    pub fn category(&self) -> Option<&str>
    {
        return match self
        {
            Self::Squares(_) => None,
            Self::Parts(parts) => Some(&parts.category),
        };
    }
}

/// Where the player has been in one save.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Explored
{
    Squares(ExploredSquares),
    Parts(ExploredParts),
}

/// The squares of one save, over the whole world of the map.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExploredSquares
{
    pub columns: usize,
    pub rows: usize,
    /// One for each square, column by column from the west, each from the north.
    pub seen: Vec<bool>,
    /// The south-western and the north-eastern corner of the grid.
    pub world_min: [f64; 2],
    pub world_max: [f64; 2],
    /// How far the map goes. The game shows the ground beyond the grid like the
    /// square next to it.
    #[serde(skip)]
    pub reach: Bounds,
}

/// The parts of the city in one save.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExploredParts
{
    pub category: String,
    pub parts: Vec<ExploredPart>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExploredPart
{
    pub item: String,
    pub name: String,
    pub is_seen: bool,
    /// Empty for one that a flat map cannot show.
    #[serde(skip)]
    pub outlines: Vec<Vec<[f64; 2]>>,
}

/// More names than this are not written out.
const NAMES_AT_MOST: usize = 8;
/// Beyond so many squares a share says more than their number.
const COUNTED_SQUARES: usize = 400;

impl Explored
{
    /// How many squares or parts the player has been to, and of how many.
    pub fn counts(&self) -> (usize, usize)
    {
        return match self
        {
            Self::Squares(grid) => (grid.seen.iter().filter(|is_seen| return **is_seen).count(), grid.seen.len()),
            Self::Parts(parts) => (parts.parts.iter().filter(|part| return part.is_seen).count(), parts.parts.len()),
        };
    }

    /// What is still to be seen, such as `44 of 100 squares`; nothing when all was.
    pub fn left_in_words(&self) -> Option<String>
    {
        let (seen, total) = self.counts();
        let left = total.checked_sub(seen).filter(|left| return *left > 0)?;
        return Some(match self
        {
            Self::Squares(_) if total > COUNTED_SQUARES =>
            {
                let share = left.saturating_mul(100).checked_div(total)?;
                if share == 0 { "less than 1% of the map".to_string() } else { format!("{share}% of the map") }
            }
            Self::Squares(_) => format!("{left} of {total} squares"),
            Self::Parts(_) => format!("{left} of {total}"),
        });
    }

    /// The names of the parts that are still to be seen, while they are few.
    pub fn names_left(&self) -> Option<String>
    {
        let Self::Parts(parts) = self else
        {
            return None;
        };
        let names: Vec<&str> = parts.parts.iter().filter(|part| return !part.is_seen).map(|part| return part.name.as_str()).collect();
        return (1..=NAMES_AT_MOST).contains(&names.len()).then(|| return names.join(", "));
    }
}

impl ExploredSquares
{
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
    /// north-western one. Those around the grid lie at the end of the map.
    pub fn corner(&self, column: usize, row: usize) -> [f64; 2]
    {
        // cast: allow a grid has a few hundred squares on each side
        let share = |step: usize, steps: usize| return step as f64 / steps.max(1) as f64;
        let ([west, south], [east, north]) = (self.world_min, self.world_max);
        let ([far_west, far_south], [far_east, far_north]) = self.reach;
        let x = match column
        {
            0 => west.min(far_west),
            last if last == self.columns => east.max(far_east),
            _ => west + (east - west) * share(column, self.columns),
        };
        let y = match row
        {
            0 => north.max(far_north),
            last if last == self.rows => south.min(far_south),
            _ => north - (north - south) * share(row, self.rows),
        };
        return [x, y];
    }
}

/// What a save says about it; nothing when it has none. `map` is how far the
/// picture goes, where that is known.
pub(super) fn explored_in(
    spec: &ExploredSpec,
    outlines: &[NamedArea],
    progress: &ProgressLayout,
    report: &ProgressReport,
    annotated: &AnnotatedLayout,
    map: Option<Bounds>,
) -> Option<Explored>
{
    return match spec
    {
        ExploredSpec::Squares(spec) => squares_in(spec, annotated, map).map(Explored::Squares),
        ExploredSpec::Parts(spec) => parts_in(spec, outlines, progress, report).map(Explored::Parts),
    };
}

fn squares_in(spec: &SquaresSpec, annotated: &AnnotatedLayout, map: Option<Bounds>) -> Option<ExploredSquares>
{
    let count = spec.columns.checked_mul(spec.rows)?;
    let saved: Vec<bool> = match &spec.source
    {
        SquareSource::Elements { array, field } =>
        {
            let values: BTreeMap<&str, &serde_json::Value> =
                annotated.fields.iter().map(|field| return (field.path.as_str(), &field.value)).collect();
            let seen = (0..count).map(|index| {
                return values.get(format!("{array}[{index}].{field}").as_str())?.as_i64().map(|number| return number != 0);
            });
            seen.collect::<Option<_>>()?
        }
        SquareSource::Bytes { field, seen_from } =>
        {
            let bytes = annotated.fields.iter().find(|known| return known.path == *field)?;
            seen_bytes(bytes.value.as_str()?, *seen_from)?
        }
    };
    let seen = if spec.is_by_rows { by_columns(&saved, spec.columns, spec.rows)? } else { saved };
    if seen.len() != count
    {
        return None;
    }
    let (world_min, world_max) = spec.world;
    return Some(ExploredSquares { columns: spec.columns, rows: spec.rows, seen, world_min, world_max, reach: map.unwrap_or(spec.world) });
}

/// The squares column by column, of a save that has them row by row.
fn by_columns(saved: &[bool], columns: usize, rows: usize) -> Option<Vec<bool>>
{
    let places = (0..columns).flat_map(|column| return (0..rows).map(move |row| return (column, row)));
    return places.map(|(column, row)| return saved.get(row.checked_mul(columns)?.checked_add(column)?).copied()).collect();
}

/// Which of the bytes, written as hexadecimal digits, are at least `seen_from`.
fn seen_bytes(digits: &str, seen_from: u8) -> Option<Vec<bool>>
{
    let (pairs, rest) = digits.as_bytes().as_chunks::<2>();
    let byte = |pair: &[u8; 2]| return u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
    if !rest.is_empty()
    {
        return None;
    }
    return pairs.iter().map(|pair| return byte(pair).map(|value| return value >= seen_from)).collect();
}

fn parts_in(spec: &PartsSpec, outlines: &[NamedArea], progress: &ProgressLayout, report: &ProgressReport) -> Option<ExploredParts>
{
    let definition = progress.categories.iter().find(|category| return category.id == spec.category)?;
    let standing = report.categories.iter().find(|category| return category.id == spec.category)?;
    let parts = definition.items.iter().zip(&standing.item_states).map(|(item, state)| {
        return ExploredPart {
            item: item.id.clone(),
            name: item.name.clone(),
            is_seen: *state == Some(true),
            outlines: outlines_of(outlines, &item.id),
        };
    });
    return Some(ExploredParts { category: spec.category.clone(), parts: parts.collect() });
}

/// The outlines of a part of the city that the codec gave.
pub(super) fn outlines_of(areas: &[NamedArea], item: &str) -> Vec<Vec<[f64; 2]>>
{
    return areas.iter().filter(|area| return area.name == item).map(|area| return area.outline.clone()).collect();
}

/// `[explored]` as the package writes it.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExploredSchema
{
    array: Option<String>,
    field: Option<String>,
    bytes: Option<String>,
    seen_from: Option<u8>,
    grid: Option<[usize; 2]>,
    #[serde(default)]
    order: SquareOrder,
    world_min: Option<[f64; 2]>,
    world_max: Option<[f64; 2]>,
    category: Option<String>,
    outlines: Option<OutlinesSchema>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum SquareOrder
{
    #[default]
    Columns,
    Rows,
}

/// More squares on a side than any game's grid has.
const MOST_SQUARES: usize = 256;

fn wrong(reason: &str) -> AppError
{
    return AppError::Usage(format!("world-map.toml explored {reason}"));
}

/// `map` is the area of the package's transform, which the grid lies over when it
/// has no bounds of its own.
pub(super) fn parse_explored(schema: ExploredSchema, map: Option<Bounds>) -> Result<ExploredSpec, AppError>
{
    let is_named = |text: &String| return !text.is_empty();
    if let Some(category) = schema.category.filter(is_named)
    {
        let ids = schema.outlines.as_ref().map(|outlines| return outlines.ids).unwrap_or_default();
        let codec = schema.outlines.map(|outlines| return outlines.codec).filter(is_named);
        let has_squares = schema.array.is_some() || schema.bytes.is_some() || schema.grid.is_some();
        return match codec
        {
            Some(codec) if !has_squares => Ok(ExploredSpec::Parts(PartsSpec { category, codec, ids })),
            _ => Err(wrong("with a `category` needs `outlines` with a `codec`, and no squares")),
        };
    }
    let source = match (schema.array.filter(is_named), schema.field.filter(is_named), schema.bytes.filter(is_named))
    {
        (Some(array), Some(field), None) if schema.seen_from.is_none() => SquareSource::Elements { array, field },
        (None, None, Some(field)) => SquareSource::Bytes { field, seen_from: schema.seen_from.unwrap_or(1).max(1) },
        _ => return Err(wrong("needs an `array` and its `field`, or `bytes`, or a `category` with its `outlines`")),
    };
    let is_sensible = |side: usize| return (1..=MOST_SQUARES).contains(&side);
    let Some([columns, rows]) = schema.grid.filter(|[columns, rows]| return is_sensible(*columns) && is_sensible(*rows)) else
    {
        return Err(wrong(&format!("needs a `grid` of 1 to {MOST_SQUARES} columns and rows")));
    };
    let own = match (schema.world_min, schema.world_max)
    {
        (Some([west, south]), Some([east, north])) if west < east && south < north => Some(([west, south], [east, north])),
        (None, None) => None,
        _ => return Err(wrong("needs a `world_min` south-west of its `world_max`, or none of the two")),
    };
    let Some(world) = own.or(map) else
    {
        return Err(wrong("lies over `world_min` and `world_max` of the transform, or has its own"));
    };
    return Ok(ExploredSpec::Squares(SquaresSpec {
        source,
        columns,
        rows,
        is_by_rows: schema.order == SquareOrder::Rows,
        world,
    }));
}

#[cfg(test)]
mod tests
{
    use super::*;

    const WORLD: Bounds = ([-300.0, -100.0], [300.0, 100.0]);

    fn grid(seen: [bool; 6]) -> ExploredSquares
    {
        return ExploredSquares { columns: 3, rows: 2, seen: seen.to_vec(), world_min: WORLD.0, world_max: WORLD.1, reach: WORLD };
    }

    fn parsed(text: &str, map: Option<Bounds>) -> Result<ExploredSpec, String>
    {
        let schema = toml::from_str(text).map_err(|err| return err.to_string())?;
        return parse_explored(schema, map).map_err(|err| return err.to_string());
    }

    #[test]
    fn a_square_is_found_by_its_column_and_its_row_from_the_north()
    {
        let squares = grid([false, true, false, false, true, false]);
        assert_eq!([squares.is_seen(0, 1), squares.is_seen(2, 0), squares.is_seen(1, 1)], [Some(true), Some(true), Some(false)]);
        assert_eq!([squares.is_seen(3, 0), squares.is_seen(0, 2)], [None, None]);
        assert_eq!([squares.corner(0, 0), squares.corner(1, 1), squares.corner(3, 2)], [[-300.0, 100.0], [-100.0, 0.0], [300.0, -100.0]]);
        let words = Explored::Squares(squares).left_in_words();
        assert_eq!(words.as_deref(), Some("4 of 6 squares"));
        assert_eq!(Explored::Squares(grid([true; 6])).left_in_words(), None);
    }

    #[test]
    fn what_lies_beyond_the_grid_is_like_the_square_next_to_it()
    {
        let squares = ExploredSquares { reach: ([-500.0, -150.0], [300.0, 400.0]), ..grid([true; 6]) };
        assert_eq!([squares.corner(0, 0), squares.corner(1, 1), squares.corner(3, 2)], [[-500.0, 400.0], [-100.0, 0.0], [300.0, -150.0]]);
    }

    #[test]
    fn bytes_are_read_along_the_rows_and_seen_from_a_value_on()
    {
        let text = "bytes = \"map.fog\"\nseen_from = 128\ngrid = [3, 2]\norder = \"rows\"\nworld_min = [-300, -100]\nworld_max = [300, 100]";
        let Ok(ExploredSpec::Squares(spec)) = parsed(text, None) else
        {
            panic!("it parses");
        };
        assert_eq!(spec.source, SquareSource::Bytes { field: "map.fog".to_string(), seen_from: 128 });
        assert_eq!((spec.is_by_rows, spec.world), (true, WORLD));
        // The north has the last of three, the south the first.
        let saved = seen_bytes("007fff800000", 128).expect("they are bytes");
        assert_eq!(saved, [false, false, true, true, false, false]);
        assert_eq!(by_columns(&saved, 3, 2), Some(vec![false, true, false, false, true, false]));
        assert_eq!(by_columns(&saved, 3, 3), None, "too few");
        assert_eq!([seen_bytes("007", 1), seen_bytes("zz", 1)], [None, None]);
    }

    #[test]
    fn many_squares_are_a_share_and_few_parts_have_their_names()
    {
        let many = |left: usize| {
            let seen = (0..1000).map(|index| return index >= left).collect();
            return Explored::Squares(ExploredSquares { columns: 100, rows: 10, seen, ..grid([true; 6]) }).left_in_words();
        };
        assert_eq!([many(364), many(3), many(0)], [Some("36% of the map".to_string()), Some("less than 1% of the map".to_string()), None]);
        let parts = |left: usize| {
            let part = |index: usize| return ExploredPart { item: String::new(), name: format!("Quarter {index}"), is_seen: index >= left, outlines: Vec::new() };
            return Explored::Parts(ExploredParts { category: "quarters".to_string(), parts: (0..12).map(part).collect() });
        };
        assert_eq!((parts(2).left_in_words().as_deref(), parts(2).names_left().as_deref()), (Some("2 of 12"), Some("Quarter 0, Quarter 1")));
        assert_eq!((parts(9).left_in_words().as_deref(), parts(9).names_left()), (Some("9 of 12"), None));
        assert_eq!((parts(0).left_in_words(), parts(0).names_left()), (None, None));
    }

    #[test]
    fn a_table_needs_squares_with_bounds_or_a_category_with_outlines()
    {
        let squares = "array = \"fog\"\nfield = \"value\"\n";
        let Ok(ExploredSpec::Squares(spec)) = parsed(&format!("{squares}grid = [10, 10]"), Some(WORLD)) else
        {
            panic!("it parses");
        };
        assert_eq!((spec.world, spec.is_by_rows), (WORLD, false));
        let refused = |text: &str, map: Option<Bounds>| return parsed(text, map).expect_err(text);
        assert!(refused(&format!("{squares}grid = [10, 10]"), None).contains("`world_min`"));
        assert!(refused(&format!("{squares}grid = [0, 10]"), Some(WORLD)).contains("`grid`"));
        assert!(refused(&format!("{squares}bytes = \"fog\"\ngrid = [10, 10]"), Some(WORLD)).contains("or `bytes`"));
        assert!(refused(&format!("{squares}grid = [10, 10]\nworld_min = [0, 0]"), Some(WORLD)).contains("south-west"));
        assert!(refused("category = \"quarters\"", Some(WORLD)).contains("`outlines`"));
        let parts = parsed("category = \"quarters\"\noutlines = { codec = \"demo.quarters\" }", None).expect("it parses");
        assert_eq!((parts.category(), parts.codec()), (Some("quarters"), Some("demo.quarters")));
    }
}
