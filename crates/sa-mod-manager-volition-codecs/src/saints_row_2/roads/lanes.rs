//! The lanes the game's traffic drives by, as the city file has them.

use sa_mod_manager_road_network::RoadKind;

use super::super::city::SEA_LEVEL;
use crate::{read_u16, read_u32};

/// How long the lists are together, before anything else. Places count from after it.
const SIZE_BYTES: usize = 4;
/// The numbers and places of the lists come first.
const HEADER_BYTES: usize = 0x88;
/// Three numbers of four bytes: x, height and z.
const POINT_BYTES: usize = 12;
const LANE_BYTES: usize = 60;
const NUMBER_BYTES: usize = 2;
/// What stands where the number of a lane would, when there is none.
const NO_LANE: u16 = u16::MAX;

const HIGHWAY: u32 = 0x10;
/// A street with traffic.
const STREET: u32 = 0x400;
/// Yards, alleys, driveways and other small ways.
const NARROW: u32 = 0x8 | 0x100 | 0x1000 | 0x8000;
/// Small ways, and those of the boats that are not marked as such.
const SMALL_WAY: u32 = 0x100;
/// Not for a car, or not on the map: the pit lane of the race track, aircraft, boats, the
/// runway, and what lies inside of buildings and caves.
const NO_ROAD: u32 = 0x2000 | 0x2_0000 | 0x4_0000 | 0x20_0000 | 0x40_0000;

/// How high above the sea its ways lie, in metres.
const ABOVE_THE_SEA: f32 = 1.5;
const LEVEL: f32 = 0.1;

/// A piece of a curve: where it starts, the two places that bend it, and where it ends.
type Bend = [[f64; 2]; 4];

/// A lane, driven from the start of its curve to the end.
pub(super) struct Lane
{
    /// Nothing for a lane that is no road.
    pub(super) kind: Option<RoadKind>,
    pub(super) length: f64,
    curve: Vec<Bend>,
    /// The lanes that go on where it ends.
    pub(super) next: Vec<usize>,
    /// The lane at its side, in the same direction or in the other.
    pub(super) beside: Option<usize>,
}

impl Lane
{
    pub(super) fn start(&self) -> [f64; 2]
    {
        return self.curve.first().map_or([0.0; 2], |[start, ..]| return *start);
    }

    pub(super) fn end(&self) -> [f64; 2]
    {
        return self.curve.last().map_or([0.0; 2], |[.., end]| return *end);
    }

    /// Whether another lane goes about the same way and not back.
    pub(super) fn has_direction_of(&self, other: &Self) -> bool
    {
        let ([from_x, from_z], [to_x, to_z]) = (self.start(), self.end());
        let ([other_x, other_z], [end_x, end_z]) = (other.start(), other.end());
        return (to_x - from_x) * (end_x - other_x) + (to_z - from_z) * (end_z - other_z) > 0.0;
    }

    /// The place at this share of its curve.
    pub(super) fn at(&self, share: f64) -> [f64; 2]
    {
        // cast: allow a lane has a handful of pieces
        let (count, last) = (self.curve.len() as f64, self.curve.len().saturating_sub(1));
        let along = share.clamp(0.0, 1.0) * count;
        // cast: allow it is between nothing and the number of pieces
        let piece = (along as usize).min(last);
        let Some(bend) = self.curve.get(piece) else
        {
            return [0.0; 2];
        };
        // cast: allow a lane has a handful of pieces
        let to = along - piece as f64;
        let from = 1.0 - to;
        let weights = [from * from * from, 3.0 * from * from * to, 3.0 * from * to * to, to * to * to];
        return bend.iter().zip(weights).fold([0.0; 2], |[x, z], ([at_x, at_z], weight)| return [x + at_x * weight, z + at_z * weight]);
    }
}

/// Every lane of a city file; nothing when it has none or its lists do not hold together.
pub(super) fn lanes(city: &[u8]) -> Option<Vec<Lane>>
{
    let lists = (0..city.len()).step_by(4).find_map(|start| return Lists::at(city, start))?;
    return (0..lists.count).map(|index| return lists.lane(index)).collect();
}

/// The lists of the lanes, by where each starts in the bytes.
struct Lists<'city>
{
    bytes: &'city [u8],
    count: usize,
    points: usize,
    /// The place that bends the curve towards each point, and the one that bends it away.
    towards: usize,
    away: usize,
    lanes: usize,
    next: usize,
}

impl<'city> Lists<'city>
{
    /// The lists that start here. Each has to begin where the one before it ends.
    fn at(city: &'city [u8], start: usize) -> Option<Self>
    {
        let from = start.checked_add(SIZE_BYTES)?;
        let number = |place: usize| return usize::try_from(read_u32(city, start.checked_add(place.checked_mul(4)?)?)?).ok();
        let points = number(4).filter(|points| return *points == HEADER_BYTES)?;
        let bytes = city.get(from..from.checked_add(number(0)?)?)?;
        let after = |list: usize, count: usize, each: usize| return list.checked_add(count.checked_mul(each)?);
        let (count, lanes) = (number(1)?, number(2)?);
        let (towards, away) = (number(6)?, number(8)?);
        let next = number(10)?;
        let holds_together = towards == after(points, number(3)?, POINT_BYTES)?
            && away == after(towards, number(5)?, POINT_BYTES)?
            && lanes == after(away, number(7)?, POINT_BYTES)?
            && next == after(lanes, count, LANE_BYTES)?
            && count > 0;
        return holds_together.then_some(Self { bytes, count, points, towards, away, lanes, next });
    }

    fn lane(&self, index: usize) -> Option<Lane>
    {
        let record = self.bytes.get(self.lanes.checked_add(index.checked_mul(LANE_BYTES)?)?..)?.first_chunk::<LANE_BYTES>()?;
        let number = |offset: usize| return read_u32(record, offset);
        let short = |offset: usize| return read_u16(record, offset).map(usize::from);
        let points = usize::try_from(number(12)?).ok().filter(|points| return *points >= 2)?;
        let along = |list: usize, offset: usize| {
            // cast: allow one of the offsets is a step before its list, and is kept as such
            let first = list.checked_add_signed(isize::try_from(number(offset)?.cast_signed()).ok()?)?;
            return Some(move |place: usize| return self.point(first.checked_add(place.checked_mul(POINT_BYTES)?)?));
        };
        let (place, towards, away) = (along(self.points, 0)?, along(self.towards, 4)?, along(self.away, 8)?);
        let mut curve = Vec::new();
        let mut is_on_water = false;
        for (from, to) in (0..points).zip(1..points)
        {
            // What leads to a point is kept with the number of the point.
            let piece = [place(from)?, away(from)?, towards(to)?, place(to)?];
            is_on_water |= [from, to].iter().zip([piece.first()?, piece.last()?]).any(|(_, [_, height, _])| return is_at_the_sea(*height));
            curve.push(piece.map(|[x, _, z]| return [f64::from(x), f64::from(z)]));
        }
        let (first_next, next_count) = (short(48)?, usize::from(*record.get(44)?));
        let next = (0..next_count)
            .map(|place| {
                let offset = first_next.checked_add(place)?.checked_mul(NUMBER_BYTES)?;
                return read_u16(self.bytes, self.next.checked_add(offset)?).map(usize::from);
            })
            .collect::<Option<Vec<usize>>>()?;
        let length = f64::from(f32::from_bits(number(20)?));
        let beside = read_u16(record, 56).filter(|lane| return *lane != NO_LANE).map(usize::from);
        return Some(Lane { kind: kind_of(number(16)?, is_on_water), length, curve, next, beside });
    }

    fn point(&self, start: usize) -> Option<[f32; 3]>
    {
        let [x, height, z] = self.bytes.get(start..)?.first_chunk::<POINT_BYTES>()?.as_chunks::<4>().0 else
        {
            return None;
        };
        let point = [*x, *height, *z].map(f32::from_le_bytes);
        return point.iter().all(|number| return number.is_finite()).then_some(point);
    }
}

fn is_at_the_sea(height: f32) -> bool
{
    return (height - SEA_LEVEL - ABOVE_THE_SEA).abs() < LEVEL;
}

fn kind_of(flags: u32, is_on_water: bool) -> Option<RoadKind>
{
    if flags & NO_ROAD != 0 || flags & SMALL_WAY != 0 && is_on_water
    {
        return None;
    }
    if flags & HIGHWAY != 0
    {
        return Some(RoadKind::Highway);
    }
    // The way out of a driveway has no flag at all.
    let is_street = flags & STREET != 0 && flags & NARROW == 0;
    return Some(if is_street { RoadKind::Street } else { RoadKind::Lane });
}
