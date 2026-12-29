//! Textures that are packed in blocks of four by four dots, as graphics cards read them: BC1 to BC5, which older
//! games call DXT1 to DXT5, and BC7. Each block is unpacked on its own.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

/// How a block keeps its dots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind
{
    /// Colours, and dots that are seen through or not. DXT1.
    Bc1,
    /// Colours, and sixteen steps of cover for each dot. DXT3.
    Bc2,
    /// Colours and cover that goes from one value to another. DXT5.
    Bc3,
    /// One value: grey, height, roughness.
    Bc4,
    /// Two values, mostly the direction of a surface.
    Bc5,
    Bc7,
}

type Dot = [u8; 4];

impl BlockKind
{
    /// How many bytes a block takes.
    #[must_use]
    pub fn bytes(self) -> usize
    {
        return if matches!(self, Self::Bc1 | Self::Bc4) { 8 } else { 16 };
    }

    fn block(self, bytes: &[u8]) -> [Dot; 16]
    {
        let half = |from: usize| return bytes.get(from..from.saturating_add(8)).and_then(|half| return half.first_chunk::<8>()).copied().unwrap_or_default();
        return match self
        {
            Self::Bc1 => colours(half(0), true),
            Self::Bc2 =>
            {
                let cover = u64::from_le_bytes(half(0));
                with_cover(colours(half(8), false), |index| return low_byte(cover >> index.saturating_mul(4) & 0xF).saturating_mul(17))
            }
            Self::Bc3 =>
            {
                let cover = steps(half(0));
                with_cover(colours(half(8), false), |index| return cover.get(index).copied().unwrap_or_default())
            }
            Self::Bc4 => steps(half(0)).map(|grey| return [grey, grey, grey, u8::MAX]),
            Self::Bc5 =>
            {
                let (red, green) = (steps(half(0)), steps(half(8)));
                std::array::from_fn(|index| {
                    let (red, green) = (red.get(index).copied().unwrap_or(0), green.get(index).copied().unwrap_or(0));
                    return [red, green, third_direction(red, green), u8::MAX];
                })
            }
            Self::Bc7 => fine_block(u128::from_le_bytes(bytes.first_chunk::<16>().copied().unwrap_or_default())),
        };
    }

    /// The dots of a picture, row by row: red, green, blue and cover. Nothing when there are too few bytes.
    #[must_use]
    pub fn dots(self, bytes: &[u8], width: usize, height: usize) -> Option<Vec<Dot>>
    {
        let across = width.div_ceil(4);
        let needed = across.checked_mul(height.div_ceil(4))?.checked_mul(self.bytes())?;
        let mut dots = vec![[0; 4]; width.checked_mul(height)?];
        for (index, block) in bytes.get(..needed)?.chunks_exact(self.bytes()).enumerate()
        {
            let (left, top) = (index.checked_rem(across)?.saturating_mul(4), index.checked_div(across)?.saturating_mul(4));
            for (place, dot) in self.block(block).into_iter().enumerate()
            {
                let (column, row) = (left.saturating_add(place & 3), top.saturating_add(place >> 2));
                // The last blocks reach over the edge of a picture whose sides are no multiple of four.
                if column < width && let Some(into) = dots.get_mut(row.saturating_mul(width).saturating_add(column))
                {
                    *into = dot;
                }
            }
        }
        return Some(dots);
    }
}

fn low_byte(number: u64) -> u8
{
    return u8::try_from(number & 0xFF).unwrap_or(0);
}

fn with_cover(dots: [Dot; 16], cover: impl Fn(usize) -> u8) -> [Dot; 16]
{
    let mut index = 0_usize;
    return dots.map(|[red, green, blue, _]| {
        let dot = [red, green, blue, cover(index)];
        index = index.saturating_add(1);
        return dot;
    });
}

/// Between two values, `part` of `whole` on the way to the second.
fn between(from: u8, to: u8, part: u32, whole: u32) -> u8
{
    let sum = u32::from(from).saturating_mul(whole.saturating_sub(part)).saturating_add(u32::from(to).saturating_mul(part));
    return u8::try_from(sum.checked_div(whole).unwrap_or(0)).unwrap_or(u8::MAX);
}

/// Two colours of 5, 6 and 5 bits, and for each dot which of four steps between them it is.
fn colours(bytes: [u8; 8], can_be_seen_through: bool) -> [Dot; 16]
{
    let number = u64::from_le_bytes(bytes);
    let colour = |bits: u64| {
        let (red, green, blue) = (bits >> 11 & 0x1F, bits >> 5 & 0x3F, bits & 0x1F);
        return [red << 3 | red >> 2, green << 2 | green >> 4, blue << 3 | blue >> 2].map(low_byte);
    };
    let (first, second) = (number & 0xFFFF, number >> 16 & 0xFFFF);
    let (from, to) = (colour(first), colour(second));
    let mixed = |part: u32, whole: u32| {
        let ([red, green, blue], [to_red, to_green, to_blue]) = (from, to);
        return [between(red, to_red, part, whole), between(green, to_green, part, whole), between(blue, to_blue, part, whole), u8::MAX];
    };
    let steps = if first > second || !can_be_seen_through
    {
        [mixed(0, 3), mixed(3, 3), mixed(1, 3), mixed(2, 3)]
    }
    else
    {
        [mixed(0, 2), mixed(2, 2), mixed(1, 2), [0; 4]]
    };
    return std::array::from_fn(|index| {
        let step = number >> index.saturating_mul(2).saturating_add(32) & 3;
        return usize::try_from(step).ok().and_then(|step| return steps.get(step)).copied().unwrap_or_default();
    });
}

/// Two values, and for each dot which of eight steps between them it is.
fn steps(bytes: [u8; 8]) -> [u8; 16]
{
    let number = u64::from_le_bytes(bytes);
    let (from, to) = (low_byte(number), low_byte(number >> 8));
    return std::array::from_fn(|index| {
        let step = u32::try_from(number >> index.saturating_mul(3).saturating_add(16) & 7).unwrap_or(0);
        return match (step, from > to)
        {
            (0, _) => from,
            (1, _) => to,
            (step, true) => between(from, to, step.saturating_sub(1), 7),
            (6, false) => 0,
            (7, false) => u8::MAX,
            (step, false) => between(from, to, step.saturating_sub(1), 5),
        };
    });
}

/// A direction has the length 1, so two of its parts tell the third.
fn third_direction(red: u8, green: u8) -> u8
{
    let part = |value: u8| return f32::from(value) / 127.5 - 1.0;
    let rest = 1.0 - part(red) * part(red) - part(green) * part(green);
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "it lies between 127.5 and 255")]
    return ((rest.max(0.0).sqrt() + 1.0) * 127.5) as u8;
}

/// How a block of BC7 is built. There are eight ways, and the first bit that is set tells which.
struct Build
{
    groups: usize,
    /// How many bits say how the block is divided into groups.
    division: u32,
    /// Whether two bits say which colour changed its place with the cover.
    has_rotation: bool,
    /// Whether one bit says that the finer steps are those of the colours.
    has_choice: bool,
    colour: u32,
    cover: u32,
    /// Whether each end has one more bit, or both ends of a group share one.
    own_bit: bool,
    shared_bit: bool,
    steps: u32,
    cover_steps: u32,
}

const fn build(groups: usize, division: u32, turns: [bool; 2], [colour, cover]: [u32; 2], bits: [bool; 2], [steps, cover_steps]: [u32; 2]) -> Build
{
    let ([has_rotation, has_choice], [own_bit, shared_bit]) = (turns, bits);
    return Build { groups, division, has_rotation, has_choice, colour, cover, own_bit, shared_bit, steps, cover_steps };
}

const BUILDS: [Build; 8] = [
    build(3, 4, [false, false], [4, 0], [true, false], [3, 0]),
    build(2, 6, [false, false], [6, 0], [false, true], [3, 0]),
    build(3, 6, [false, false], [5, 0], [false, false], [2, 0]),
    build(2, 6, [false, false], [7, 0], [true, false], [2, 0]),
    build(1, 0, [true, true], [5, 6], [false, false], [2, 3]),
    build(1, 0, [true, false], [7, 8], [false, false], [2, 2]),
    build(1, 0, [false, false], [7, 7], [true, false], [4, 0]),
    build(2, 6, [false, false], [5, 5], [true, false], [2, 0]),
];

/// Which of two groups each dot of a block belongs to, for the 64 ways to divide one.
const OF_TWO: [&[u8; 16]; 64] = [
    b"0011001100110011", b"0001000100010001", b"0111011101110111", b"0001001100110111",
    b"0000000100010011", b"0011011101111111", b"0001001101111111", b"0000000100110111",
    b"0000000000010011", b"0011011111111111", b"0000000101111111", b"0000000000010111",
    b"0001011111111111", b"0000000011111111", b"0000111111111111", b"0000000000001111",
    b"0000100011101111", b"0111000100000000", b"0000000010001110", b"0111001100010000",
    b"0011000100000000", b"0000100011001110", b"0000000010001100", b"0111001100110001",
    b"0011000100010000", b"0000100010001100", b"0110011001100110", b"0011011001101100",
    b"0001011111101000", b"0000111111110000", b"0111000110001110", b"0011100110011100",
    b"0101010101010101", b"0000111100001111", b"0101101001011010", b"0011001111001100",
    b"0011110000111100", b"0101010110101010", b"0110100101101001", b"0101101010100101",
    b"0111001111001110", b"0001001111001000", b"0011001001001100", b"0011101111011100",
    b"0110100110010110", b"0011110011000011", b"0110011010011001", b"0000011001100000",
    b"0100111001000000", b"0010011100100000", b"0000001001110010", b"0000010011100100",
    b"0110110010010011", b"0011011011001001", b"0110001110011100", b"0011100111000110",
    b"0110110011001001", b"0110001100111001", b"0111111010000001", b"0001100011100111",
    b"0000111100110011", b"0011001111110000", b"0010001011101110", b"0100010001110111",
];
/// The same for three groups.
const OF_THREE: [&[u8; 16]; 64] = [
    b"0011001102212222", b"0001001122112221", b"0000200122112211", b"0222002200110111",
    b"0000000011221122", b"0011001100220022", b"0022002211111111", b"0011001122112211",
    b"0000000011112222", b"0000111111112222", b"0000111122222222", b"0012001200120012",
    b"0112011201120112", b"0122012201220122", b"0011011211221222", b"0011200122002220",
    b"0001001101121122", b"0111001120012200", b"0000112211221122", b"0022002200221111",
    b"0111011102220222", b"0001000122212221", b"0000001101220122", b"0000110022102210",
    b"0122012200110000", b"0012001211222222", b"0110122112210110", b"0000011012211221",
    b"0022110211020022", b"0110011020022222", b"0011012201220011", b"0000200022112221",
    b"0000000211221222", b"0222002200120011", b"0011001200220222", b"0120012001200120",
    b"0000111122220000", b"0120120120120120", b"0120201212010120", b"0011220011220011",
    b"0011112222000011", b"0101010122222222", b"0000000021212121", b"0022112200221122",
    b"0022001100220011", b"0220122102201221", b"0101222222220101", b"0000212121212121",
    b"0101010101012222", b"0222011102220111", b"0002111200021112", b"0000211221122112",
    b"0222011101110222", b"0002111211120002", b"0110011001102222", b"0000000021122112",
    b"0110011022222222", b"0022001100110022", b"0022112211220022", b"0000000000002112",
    b"0002000100020001", b"0222122202221222", b"0101222222222222", b"0111201122012220",
];
/// The dot of the second of two groups whose place between the colours is told with one bit less.
const ANCHOR_OF_TWO: [usize; 64] = [
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
    15, 2, 8, 2, 2, 8, 8, 15, 2, 8, 2, 2, 8, 8, 2, 2,
    15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6,
    6, 2, 6, 8, 15, 15, 2, 2, 15, 15, 15, 15, 15, 2, 2, 15,
];
/// The same for the second of three groups.
const SECOND_ANCHOR_OF_THREE: [usize; 64] = [
    3, 3, 15, 15, 8, 3, 15, 15, 8, 8, 6, 6, 6, 5, 3, 3,
    3, 3, 8, 15, 3, 3, 6, 10, 5, 8, 8, 6, 8, 5, 15, 15,
    8, 15, 3, 5, 6, 10, 8, 15, 15, 3, 15, 5, 15, 15, 15, 15,
    3, 15, 5, 5, 5, 8, 5, 10, 5, 10, 8, 13, 15, 12, 3, 3,
];
/// The same for the third of three groups.
const THIRD_ANCHOR_OF_THREE: [usize; 64] = [
    15, 8, 8, 3, 15, 15, 3, 8, 15, 15, 15, 15, 15, 15, 15, 8,
    15, 8, 15, 3, 15, 8, 15, 8, 3, 15, 6, 10, 15, 15, 10, 8,
    15, 3, 15, 10, 10, 8, 9, 10, 6, 15, 8, 15, 3, 6, 6, 8,
    15, 3, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 3, 15, 15, 8,
];

/// Reads a block from its lowest bit on.
struct Bits
{
    left: u128,
}

impl Bits
{
    fn take(&mut self, count: u32) -> u32
    {
        let taken = self.left & 1_u128.checked_shl(count).unwrap_or(0).saturating_sub(1);
        self.left = self.left.checked_shr(count).unwrap_or(0);
        return u32::try_from(taken).unwrap_or(0);
    }
}

/// How far a step is on the way from one end to the other, in parts of 64.
fn way(step: u32, bits: u32) -> u32
{
    const OF_FOUR: [u32; 4] = [0, 21, 43, 64];
    const OF_EIGHT: [u32; 8] = [0, 9, 18, 27, 37, 46, 55, 64];
    const OF_SIXTEEN: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
    let steps: &[u32] = match bits
    {
        2 => &OF_FOUR,
        3 => &OF_EIGHT,
        _ => &OF_SIXTEEN,
    };
    return usize::try_from(step).ok().and_then(|step| return steps.get(step)).copied().unwrap_or(0);
}

/// The value at a step, rounded as the makers of graphics cards agreed on.
fn at_step(from: u32, to: u32, way: u32) -> u8
{
    let sum = from.saturating_mul(64_u32.saturating_sub(way)).saturating_add(to.saturating_mul(way)).saturating_add(32);
    return u8::try_from(sum >> 6).unwrap_or(u8::MAX);
}

fn fine_block(block: u128) -> [Dot; 16]
{
    let kind = block.trailing_zeros();
    let Some(build) = usize::try_from(kind).ok().and_then(|kind| return BUILDS.get(kind)) else
    {
        return [[0; 4]; 16];
    };
    let mut bits = Bits { left: block.checked_shr(kind.saturating_add(1)).unwrap_or(0) };
    let division = usize::try_from(bits.take(build.division)).unwrap_or(0);
    let rotation = bits.take(if build.has_rotation { 2 } else { 0 });
    let colours_are_finer = bits.take(u32::from(build.has_choice)) == 1;
    let ends = ends_of(build, &mut bits);
    let group_of = |dot: usize| {
        let table = match build.groups
        {
            2 => &OF_TWO,
            3 => &OF_THREE,
            _ => return 0,
        };
        let row = table.get(division).copied().unwrap_or(b"0000000000000000");
        return row.get(dot).map_or(0, |digit| return usize::from(digit.saturating_sub(b'0')));
    };
    let anchor = |table: &[usize; 64]| return table.get(division).copied();
    let anchors = match build.groups
    {
        2 => [Some(0), anchor(&ANCHOR_OF_TWO), None],
        3 => [Some(0), anchor(&SECOND_ANCHOR_OF_THREE), anchor(&THIRD_ANCHOR_OF_THREE)],
        _ => [Some(0), None, None],
    };
    // The highest bit of these is always zero, and left out.
    let mut read = |count: u32, anchors: &[Option<usize>]| -> [u32; 16] {
        return std::array::from_fn(|dot| return bits.take(count.saturating_sub(u32::from(anchors.contains(&Some(dot))))));
    };
    let first = read(build.steps, &anchors);
    let second = if build.cover_steps > 0 { read(build.cover_steps, &[Some(0)]) } else { first };
    return std::array::from_fn(|dot| {
        let [from, to] = ends.get(group_of(dot)).copied().unwrap_or_default();
        let step = |all: &[u32; 16], bits: u32| return way(all.get(dot).copied().unwrap_or(0), bits);
        let (coarse, fine) = (step(&first, build.steps), if build.cover_steps > 0 { step(&second, build.cover_steps) } else { step(&first, build.steps) });
        let (colour, cover) = if colours_are_finer { (fine, coarse) } else { (coarse, fine) };
        let ([red, green, blue, seen], [to_red, to_green, to_blue, to_seen]) = (from, to);
        let mut found = [at_step(red, to_red, colour), at_step(green, to_green, colour), at_step(blue, to_blue, colour), at_step(seen, to_seen, cover)];
        if rotation > 0
        {
            found.swap(3, usize::try_from(rotation.saturating_sub(1)).unwrap_or(3));
        }
        return found;
    });
}

/// The two ends of each group, with all their values made eight bits wide.
fn ends_of(build: &Build, bits: &mut Bits) -> [[[u32; 4]; 2]; 3]
{
    let mut ends = [[[0; 4]; 2]; 3];
    for channel in 0..4
    {
        let count = if channel == 3 { build.cover } else { build.colour };
        for end in ends.iter_mut().take(build.groups).flatten()
        {
            if let Some(value) = end.get_mut(channel)
            {
                *value = bits.take(count);
            }
        }
    }
    let more = u32::from(build.own_bit || build.shared_bit);
    for group in ends.iter_mut().take(build.groups)
    {
        let shared = bits_for(build.shared_bit, bits);
        for end in group
        {
            let own = if build.shared_bit { shared } else { bits_for(build.own_bit, bits) };
            for (channel, value) in end.iter_mut().enumerate()
            {
                let count = if channel == 3 { build.cover } else { build.colour };
                if count == 0
                {
                    *value = u32::from(u8::MAX);
                    continue;
                }
                let width = count.saturating_add(more);
                let whole = *value << more | own;
                let high = whole << 8_u32.saturating_sub(width);
                // The lower bits repeat the highest ones, so that the largest value is 255.
                *value = high | high >> width;
            }
        }
    }
    return ends;
}

fn bits_for(is_there: bool, bits: &mut Bits) -> u32
{
    return bits.take(u32::from(is_there));
}
