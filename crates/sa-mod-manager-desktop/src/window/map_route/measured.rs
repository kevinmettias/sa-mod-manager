//! A way with the length up to each of its places, to find where somebody is on it.

pub(super) type Place = [f64; 2];

pub(super) struct Measured<L>
{
    line: L,
    lengths: Vec<f64>,
}

impl<L: AsRef<[Place]>> Measured<L>
{
    pub(super) fn of(line: L) -> Self
    {
        let places = line.as_ref();
        let mut length = 0.0;
        let mut lengths = Vec::with_capacity(places.len());
        let mut before = places.first().copied().unwrap_or_default();
        for place in places
        {
            length += (place[0] - before[0]).hypot(place[1] - before[1]);
            lengths.push(length);
            before = *place;
        }
        return Self { line, lengths };
    }

    pub(super) fn whole(&self) -> f64
    {
        return self.lengths.last().copied().unwrap_or(0.0);
    }

    /// The place after so many metres.
    pub(super) fn at(&self, length: f64) -> Option<Place>
    {
        let line = self.line.as_ref();
        let after = self.lengths.partition_point(|reached| return *reached < length);
        let to = line.get(after).or(line.last())?;
        let Some(before) = after.checked_sub(1) else
        {
            return Some(*to);
        };
        let (from, start) = (line.get(before)?, self.lengths.get(before)?);
        let long = self.lengths.get(after).map_or(0.0, |end| return end - start);
        let share = if long > 0.0 { ((length - start) / long).clamp(0.0, 1.0) } else { 0.0 };
        return Some([from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share]);
    }

    /// The way from one place on it to another, unless that is next to nothing.
    pub(super) fn direction(&self, from: f64, to: f64) -> Option<Place>
    {
        let (from, to) = (self.at(from)?, self.at(to)?);
        let way = [to[0] - from[0], to[1] - from[1]];
        return (way[0].hypot(way[1]) > 0.5).then_some(way);
    }
}
