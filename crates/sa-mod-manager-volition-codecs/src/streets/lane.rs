//! One lane that the traffic of a game drives by.

use sa_mod_manager_road_network::RoadKind;

use super::apart;

/// How long the pieces of a curve are at most, in metres, and how many it has.
const STEP: f64 = 5.0;
const MOST_STEPS: f64 = 120.0;

/// A piece of a curve: where it starts, the two places that bend it, and where it ends.
type Bend = [[f64; 2]; 4];

/// A lane, driven from the start of its curve to the end.
pub(crate) struct Lane
{
    /// Nothing for a lane that is no road.
    pub(crate) kind: Option<RoadKind>,
    pub(crate) length: f64,
    pub(crate) curve: Vec<Bend>,
    /// The lanes that go on where it ends.
    pub(crate) next: Vec<usize>,
    /// The lane at its side, in the same direction or in the other.
    pub(crate) beside: Option<usize>,
}

impl Lane
{
    /// The curve of a lane that runs straight between these places, in pieces of the same
    /// length: a share of the curve is the same share of the way then.
    pub(crate) fn along(line: &[[f64; 2]]) -> (Vec<Bend>, f64)
    {
        let legs: Vec<([f64; 2], [f64; 2], f64)> = line.iter().zip(line.iter().skip(1)).map(|(from, to)| return (*from, *to, apart(*from, *to))).collect();
        let length: f64 = legs.iter().map(|(_, _, length)| return length).sum();
        let at = |way: f64| {
            let mut left = way;
            for (from, to, length) in &legs
            {
                if left <= *length && *length > 0.0
                {
                    return between(*from, *to, left / length);
                }
                left -= length;
            }
            return line.last().copied().unwrap_or_default();
        };
        // cast: allow a lane has some hundred metres
        let count = (length / STEP).ceil().clamp(1.0, MOST_STEPS) as u32;
        let places: Vec<[f64; 2]> = (0..=count).map(|step| return at(length * f64::from(step) / f64::from(count))).collect();
        let pieces = places.iter().zip(places.iter().skip(1)).map(|(from, to)| return [*from, between(*from, *to, 1.0 / 3.0), between(*from, *to, 2.0 / 3.0), *to]);
        return (pieces.collect(), length);
    }

    pub(crate) fn start(&self) -> [f64; 2]
    {
        return self.curve.first().map_or([0.0; 2], |[start, ..]| return *start);
    }

    pub(crate) fn end(&self) -> [f64; 2]
    {
        return self.curve.last().map_or([0.0; 2], |[.., end]| return *end);
    }

    /// Whether another lane goes about the same way and not back.
    pub(crate) fn has_direction_of(&self, other: &Self) -> bool
    {
        let ([from_x, from_z], [to_x, to_z]) = (self.start(), self.end());
        let ([other_x, other_z], [end_x, end_z]) = (other.start(), other.end());
        return (to_x - from_x) * (end_x - other_x) + (to_z - from_z) * (end_z - other_z) > 0.0;
    }

    /// The place at this share of its curve.
    pub(crate) fn at(&self, share: f64) -> [f64; 2]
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

/// The place at a share of the straight way from one to the other.
pub(crate) fn between([x, z]: [f64; 2], [to_x, to_z]: [f64; 2], share: f64) -> [f64; 2]
{
    return [x + (to_x - x) * share, z + (to_z - z) * share];
}
