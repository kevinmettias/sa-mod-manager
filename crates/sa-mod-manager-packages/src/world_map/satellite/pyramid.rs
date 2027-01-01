//! The sizes a map is shown in, and the tiles of each. They are those of the map's own
//! picture, so that the one can stand in for the other.

/// One tile: how fine the level is, the finest being 0, and where in it the tile lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TilePlace
{
    pub level: usize,
    pub column: usize,
    pub row: usize,
}

/// The side of a tile without its border.
const SIDE: usize = 510;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pyramid
{
    /// The size of every level, the finest first.
    levels: Vec<[usize; 2]>,
    /// The first of them in which there is something new to see.
    finest: usize,
}

impl Pyramid
{
    /// The picture's own size. A drawing and a satellite view share the same tile
    /// addresses so one can stand in for the other. Only the latter needs all eight
    /// doublings, and only the tiles in sight are painted at that scale.
    pub const BASE_LEVEL: usize = 8;

    /// The levels of a picture of this size that shows `across` of the world, down to
    /// where a point covers `closest` of it.
    pub(super) fn of(size: [u32; 2], across: f32, closest: f32) -> Self
    {
        let own = size.map(|side| return usize::try_from(side).unwrap_or(1).max(1));
        let larger = (0..=Self::BASE_LEVEL).rev().map(|times| return (0..times).fold(own, |size, _| return size.map(|side| return side.saturating_mul(2))));
        let mut levels: Vec<[usize; 2]> = larger.collect();
        let mut smallest = own;
        while smallest[0].max(smallest[1]) > SIDE
        {
            smallest = smallest.map(|side| return side.div_ceil(2));
            levels.push(smallest);
        }
        let last = levels.len().saturating_sub(1);
        let finest = levels.iter().position(|[width, _]| return across / counted(*width) >= closest).unwrap_or(last);
        return Self { levels, finest };
    }

    #[must_use]
    pub fn finest(&self) -> usize
    {
        return self.finest;
    }

    /// The smallest level, which is one tile.
    #[must_use]
    pub fn coarsest(&self) -> usize
    {
        return self.levels.len().saturating_sub(1);
    }

    #[must_use]
    pub fn level_size(&self, level: usize) -> [usize; 2]
    {
        return self.levels.get(level).copied().unwrap_or([1, 1]);
    }

    /// Every tile of a level.
    pub(super) fn tiles(&self, level: usize) -> impl Iterator<Item = TilePlace>
    {
        let [columns, rows] = self.level_size(level).map(|side| return side.div_ceil(SIDE));
        return (0..rows).flat_map(move |row| return (0..columns).map(move |column| return TilePlace { level, column, row }));
    }

    /// Where a tile with a border of one point lies in its level, and its size with it.
    pub(super) fn bordered(&self, place: TilePlace) -> Option<([i32; 2], [usize; 2])>
    {
        let [width, height] = *self.levels.get(place.level)?;
        let side = |index: usize, whole: usize| {
            let start = index.checked_mul(SIDE)?;
            let length = whole.checked_sub(start)?.min(SIDE);
            return (length > 0).then_some((i32::try_from(start).ok()?.checked_sub(1)?, length.checked_add(2)?));
        };
        let ((left, wide), (top, high)) = (side(place.column, width)?, side(place.row, height)?);
        return Some(([left, top], [wide, high]));
    }
}

pub(super) fn counted(count: usize) -> f32
{
    // cast: allow the sides of a level are far below what an f32 holds exactly
    return count as f32;
}
