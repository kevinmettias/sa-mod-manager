//! The game's own picture of the city, asked for the colour of a place. A shape takes
//! its colour from there, so that the drawn map looks like the one the game shows.

/// The place at the upper left of the picture, and how far it reaches to the right and
/// down, in the game's metres. To the right the first coordinate falls.
const LEFT: f32 = 3564.0;
const TOP: f32 = -3116.0;
const WIDTH: f32 = 5808.0;
const HEIGHT: f32 = 5642.0;

/// How many squares a side of the picture is divided into to tell sea from land.
pub(super) const SQUARES: usize = 512;
/// How many of those are one step of a field of colours, and how many steps a side has.
const STEP: usize = 16;
const STEPS: usize = SQUARES / STEP;

const BLOCK_BYTES: usize = 8;
const BLOCK_SIDE: usize = 4;
/// The pixel that stands for its block, one of those in the middle. The two colours a
/// block is made of do not: some programs write one that no pixel has.
const MIDDLE: usize = 5;

/// A picture in the format the game has it in, of which only the blocks that are asked
/// for are unpacked.
pub(super) struct OwnMap<'file>
{
    blocks: &'file [[u8; BLOCK_BYTES]],
    /// How many blocks a side has.
    across: usize,
    /// Whether there is sea in each square, row by row.
    sea: Vec<bool>,
    sea_colors: Field,
    ground_colors: Field,
}

/// A colour for each step of the picture, with even transitions between them.
struct Field
{
    colors: Vec<[f32; 3]>,
}

impl<'file> OwnMap<'file>
{
    /// Read the picture out of its DXT1 pixels, a square with sides of `side`.
    pub(super) fn read(pixels: &'file [u8], side: usize) -> Option<Self>
    {
        let across = side / BLOCK_SIDE;
        let blocks = pixels.as_chunks::<BLOCK_BYTES>().0.get(..across.checked_mul(across)?)?;
        // A square of the grid is looked at through one of its blocks.
        let stride = across.checked_div(SQUARES).filter(|stride| return *stride > 0)?;
        let mut map = Self { blocks, across, sea: Vec::new(), sea_colors: Field::default(), ground_colors: Field::default() };
        let mut sea = Mean::new();
        let mut ground = Mean::new();
        for row in 0..SQUARES
        {
            for column in 0..SQUARES
            {
                let color = map.block_color(column.saturating_mul(stride), row.saturating_mul(stride));
                let is_sea = is_sea(color);
                map.sea.push(is_sea);
                let mean = if is_sea { &mut sea } else { &mut ground };
                if is_sea || is_open_ground(color)
                {
                    mean.add(column / STEP, row / STEP, color);
                }
            }
        }
        map.sea_colors = sea.field();
        map.ground_colors = ground.field();
        return Some(map);
    }

    /// The colour of one pixel.
    pub(super) fn color(&self, place: [f32; 2]) -> [u8; 3]
    {
        // cast: allow a picture has a few thousand pixels on a side
        let side = self.across.saturating_mul(BLOCK_SIDE);
        let [column, row] = on_picture(place).map(|share| return ((share * side as f32).max(0.0) as usize).min(side.saturating_sub(1)));
        let block = self.block(column / BLOCK_SIDE, row / BLOCK_SIDE);
        let inside = (row % BLOCK_SIDE).saturating_mul(BLOCK_SIDE).saturating_add(column % BLOCK_SIDE);
        return block.map(|block| return pixel_of(block, inside)).unwrap_or_default();
    }

    /// The colour of the sea at a place, which is a little lighter in one part of the
    /// picture than in another.
    pub(super) fn sea_color(&self, place: [f32; 2]) -> [f32; 3]
    {
        return self.sea_colors.at(on_picture(place));
    }

    /// The colour of the open ground around a place.
    pub(super) fn ground_color(&self, place: [f32; 2]) -> [f32; 3]
    {
        return self.ground_colors.at(on_picture(place));
    }

    /// Whether there is sea within `reach` squares of a place.
    pub(super) fn is_near_sea(&self, place: [f32; 2], reach: usize) -> bool
    {
        // cast: allow as in `color`
        let [column, row] = on_picture(place).map(|share| return ((share * SQUARES as f32).max(0.0) as usize).min(SQUARES.saturating_sub(1)));
        return self.has_sea(column, row, reach);
    }

    /// The same for a square of the grid.
    pub(super) fn has_sea(&self, column: usize, row: usize, reach: usize) -> bool
    {
        let around = |at: usize| return at.saturating_sub(reach)..at.saturating_add(reach).saturating_add(1).min(SQUARES);
        return around(row).any(|row| {
            let start = row.saturating_mul(SQUARES);
            let columns = around(column);
            let squares = self.sea.get(start.saturating_add(columns.start)..start.saturating_add(columns.end));
            return squares.is_some_and(|squares| return squares.contains(&true));
        });
    }

    fn block(&self, column: usize, row: usize) -> Option<&[u8; BLOCK_BYTES]>
    {
        return self.blocks.get(row.checked_mul(self.across)?.checked_add(column)?);
    }

    fn block_color(&self, column: usize, row: usize) -> [f32; 3]
    {
        return self.block(column, row).map(|block| return pixel_of(block, MIDDLE)).unwrap_or_default().map(f32::from);
    }

    /// The map with what is less than `least` squares large in the sea taken for sea.
    /// Small islands are among the shapes, and a mod signs its map there.
    pub(super) fn without_specks(mut self, least: usize) -> Self
    {
        let mut is_known = self.sea.clone();
        for first in 0..self.sea.len()
        {
            if is_known.get(first).copied().unwrap_or(true)
            {
                continue;
            }
            // Everything that hangs together with this square, in the order it is found.
            let mut found = vec![first];
            let mut next = 0;
            mark(&mut is_known, first);
            while let Some(&square) = found.get(next)
            {
                next = next.saturating_add(1);
                let column = square % SQUARES;
                let beside = [(column > 0).then(|| return square.saturating_sub(1)), (column.saturating_add(1) < SQUARES).then(|| return square.saturating_add(1))];
                let above_and_below = [square.checked_sub(SQUARES), square.checked_add(SQUARES)];
                for square in beside.into_iter().chain(above_and_below).flatten()
                {
                    if is_known.get(square) == Some(&false)
                    {
                        mark(&mut is_known, square);
                        found.push(square);
                    }
                }
            }
            if found.len() < least
            {
                found.into_iter().for_each(|square| mark(&mut self.sea, square));
            }
        }
        return self;
    }
}

/// Where a place is on the picture, from 0 to 1 on both axes.
pub(super) fn on_picture([x, z]: [f32; 2]) -> [f32; 2]
{
    return [(LEFT - x) / WIDTH, (z - TOP) / HEIGHT];
}

/// The place in the game of a corner of the squares.
pub(super) fn square_corner(column: usize, row: usize) -> [f32; 2]
{
    // cast: allow both are at most a few hundred
    let [right, down] = [column, row].map(|at| return at as f32 / SQUARES as f32);
    return [LEFT - right * WIDTH, TOP + down * HEIGHT];
}

/// The picture has the sea in dark blue, and nothing else that is as blue as dark.
pub(super) fn is_sea([red, _, blue]: [f32; 3]) -> bool
{
    return blue > red + 22.0 && blue < 110.0;
}

/// Neither a street nor a roof nor a pavement: those are darker or lighter.
fn is_open_ground([red, green, blue]: [f32; 3]) -> bool
{
    let light = (red + green + blue) / 3.0;
    return (45.0..100.0).contains(&light) && red >= blue + 6.0;
}

fn mark(squares: &mut [bool], at: usize)
{
    if let Some(square) = squares.get_mut(at)
    {
        *square = true;
    }
}

fn channel_of(color: [f32; 3], channel: usize) -> f32
{
    return color.get(channel).copied().unwrap_or_default();
}

/// The two colours at the ends of a block, as the numbers they are kept in and as red,
/// green and blue.
fn ends_of(block: &[u8; BLOCK_BYTES]) -> [(u16, [f32; 3]); 2]
{
    let [a, b, c, d, ..] = *block;
    return [[a, b], [c, d]].map(|bytes| {
        let packed = u16::from_le_bytes(bytes);
        let part = |shift: u32, most: u16| return f32::from((packed >> shift) & most) * 255.0 / f32::from(most);
        return (packed, [part(11, 31), part(5, 63), part(0, 31)]);
    });
}

fn pixel_of(block: &[u8; BLOCK_BYTES], inside: usize) -> [u8; 3]
{
    let [(first_number, first), (second_number, second)] = ends_of(block);
    let [.., a, b, c, d] = *block;
    let which = (u32::from_le_bytes([a, b, c, d]) >> inside.saturating_mul(2).min(30)) & 3;
    let share = match (which, first_number > second_number)
    {
        (0, _) => 0.0,
        (1, _) => 1.0,
        (2, true) => 1.0 / 3.0,
        (3, true) => 2.0 / 3.0,
        (2, false) => 0.5,
        _ => return [0; 3],
    };
    // cast: allow a colour between two others is between 0 and 255
    return [0, 1, 2].map(|channel| return (channel_of(first, channel) * (1.0 - share) + channel_of(second, channel) * share) as u8);
}

/// Colours added up for each step of the picture.
struct Mean
{
    sums: Vec<([f32; 3], f32)>,
}

impl Mean
{
    fn new() -> Self
    {
        return Self { sums: vec![([0.0; 3], 0.0); STEPS * STEPS] };
    }

    fn add(&mut self, column: usize, row: usize, color: [f32; 3])
    {
        if let Some((sum, count)) = self.sums.get_mut(row.saturating_mul(STEPS).saturating_add(column))
        {
            for (sum, channel) in sum.iter_mut().zip(color)
            {
                *sum += channel;
            }
            *count += 1.0;
        }
    }

    /// The mean of each step. One with too few colours takes those around it, from as
    /// far away as it has to be.
    fn field(&self) -> Field
    {
        const ENOUGH: f32 = 12.0;
        let around = |at: usize, reach: usize| return at.saturating_sub(reach)..at.saturating_add(reach).saturating_add(1).min(STEPS);
        let mean_within = |column: usize, row: usize, reach: usize| {
            let steps = around(row, reach).flat_map(|row| return around(column, reach).map(move |column| return (column, row)));
            let sums = steps.filter_map(|(column, row)| return self.sums.get(row.saturating_mul(STEPS).saturating_add(column)));
            let (sum, count) = sums.fold(([0.0; 3], 0.0), |(sum, count), (own, own_count)| {
                return ([sum[0] + own[0], sum[1] + own[1], sum[2] + own[2]], count + own_count);
            });
            return (count >= ENOUGH).then(|| return sum.map(|sum: f32| return sum / count));
        };
        let steps = (0..STEPS).flat_map(|row| return (0..STEPS).map(move |column| return (column, row)));
        let colors = steps.map(|(column, row)| return (1..STEPS).find_map(|reach| return mean_within(column, row, reach)).unwrap_or_default());
        return Field { colors: colors.collect() };
    }
}

impl Default for Field
{
    fn default() -> Self
    {
        return Self { colors: vec![[0.0; 3]; STEPS * STEPS] };
    }
}

impl Field
{
    /// The colour at a place on the picture, from those of the four steps around it.
    fn at(&self, place: [f32; 2]) -> [f32; 3]
    {
        // cast: allow a field has few steps on a side
        let last = STEPS.saturating_sub(1);
        let [(column, right), (row, below)] = place.map(|share| {
            let at = (share * STEPS as f32 - 0.5).clamp(0.0, last as f32);
            return (at as usize, at.fract());
        });
        let color = |column: usize, row: usize| {
            let at = row.min(last).saturating_mul(STEPS).saturating_add(column.min(last));
            return self.colors.get(at).copied().unwrap_or_default();
        };
        let (next_column, next_row) = (column.saturating_add(1), row.saturating_add(1));
        let upper = mixed(color(column, row), color(next_column, row), right);
        let lower = mixed(color(column, next_row), color(next_column, next_row), right);
        return mixed(upper, lower, below);
    }
}

/// A colour between two: the first at 0 and the second at 1.
pub(super) fn mixed(first: [f32; 3], second: [f32; 3], share: f32) -> [f32; 3]
{
    return [0, 1, 2].map(|channel| return channel_of(first, channel) * (1.0 - share) + channel_of(second, channel) * share);
}
