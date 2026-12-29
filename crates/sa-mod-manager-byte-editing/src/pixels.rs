//! Bytes as a picture. Pictures, maps and tables in a file are seen at once that way, when each line of the
//! picture is as long as a row of theirs.

/// How the bytes of a picture without a header are meant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PixelKind
{
    /// One bit each, the highest first.
    Bit,
    /// One byte each, from black to white.
    #[default]
    Grey,
    /// Two bytes, with 5, 6 and 5 bits.
    Rgb565,
    /// Two bytes, with 5 bits for each colour, and the highest bit says whether it is seen.
    Argb1555,
    Rgb,
    Bgr,
    Rgba,
    Bgra,
}

impl PixelKind
{
    pub const ALL: [Self; 8] = [Self::Bit, Self::Grey, Self::Rgb565, Self::Argb1555, Self::Rgb, Self::Bgr, Self::Rgba, Self::Bgra];

    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::Bit => "bit",
            Self::Grey => "grey",
            Self::Rgb565 => "rgb565",
            Self::Argb1555 => "argb1555",
            Self::Rgb => "rgb",
            Self::Bgr => "bgr",
            Self::Rgba => "rgba",
            Self::Bgra => "bgra",
        };
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| return kind.id() == id);
    }

    /// How many bits one dot of the picture takes.
    #[must_use]
    pub fn bits(self) -> usize
    {
        return match self
        {
            Self::Bit => 1,
            Self::Grey => 8,
            Self::Rgb565 | Self::Argb1555 => 16,
            Self::Rgb | Self::Bgr => 24,
            Self::Rgba | Self::Bgra => 32,
        };
    }

    /// How many bytes a row of `width` dots takes.
    #[must_use]
    pub fn row_bytes(self, width: usize) -> usize
    {
        return width.saturating_mul(self.bits()).div_ceil(8);
    }

    /// The byte of the picture in which a dot begins.
    #[must_use]
    pub fn byte_of(self, width: usize, column: usize, row: usize) -> usize
    {
        let into = column.saturating_mul(self.bits()).checked_div(8).unwrap_or(0);
        return row.saturating_mul(self.row_bytes(width)).saturating_add(into);
    }

    fn dot(self, own: &[u8]) -> Option<[u8; 4]>
    {
        /// The highest byte that has these bits, so that all of them set is white.
        fn spread(value: u16, bits: u32) -> u8
        {
            let most = 1_u16.checked_shl(bits).unwrap_or(0).saturating_sub(1).max(1);
            return u8::try_from(value.saturating_mul(255).checked_div(most).unwrap_or(0)).unwrap_or(255);
        }
        let short = || return own.first_chunk().map(|two| return u16::from_le_bytes(*two));
        return Some(match (self, own)
        {
            (Self::Grey, [grey, ..]) => [*grey, *grey, *grey, 255],
            (Self::Rgb, [red, green, blue, ..]) | (Self::Bgr, [blue, green, red, ..]) => [*red, *green, *blue, 255],
            (Self::Rgba, [red, green, blue, seen, ..]) | (Self::Bgra, [blue, green, red, seen, ..]) => [*red, *green, *blue, *seen],
            (Self::Rgb565, _) => {
                let own = short()?;
                [spread(own >> 11, 5), spread((own >> 5) & 0x3F, 6), spread(own & 0x1F, 5), 255]
            }
            (Self::Argb1555, _) => {
                let own = short()?;
                [spread((own >> 10) & 0x1F, 5), spread((own >> 5) & 0x1F, 5), spread(own & 0x1F, 5), if own & 0x8000 == 0 { 0 } else { 255 }]
            }
            _ => return None,
        });
    }

    /// The dots of rows that are `width` wide, as red, green, blue and how much each is seen. A row that is not
    /// whole is filled up with dots that are not seen.
    #[must_use]
    pub fn dots(self, bytes: &[u8], width: usize) -> Vec<[u8; 4]>
    {
        let width = width.max(1);
        let mut dots = Vec::with_capacity(bytes.len().saturating_mul(8).checked_div(self.bits()).unwrap_or(0));
        for row in bytes.chunks(self.row_bytes(width).max(1))
        {
            let begin = dots.len();
            if self == Self::Bit
            {
                let bits = row.iter().flat_map(|byte| return (0..8_u32).rev().map(move |bit| return byte.checked_shr(bit).unwrap_or(0) & 1));
                dots.extend(bits.take(width).map(|bit| return if bit == 1 { [255; 4] } else { [0, 0, 0, 255] }));
            }
            else
            {
                dots.extend(row.chunks_exact(self.bits().div_ceil(8)).filter_map(|own| return self.dot(own)));
            }
            dots.resize(begin.saturating_add(width), [0; 4]);
        }
        return dots;
    }
}

/// So many bytes are compared for each width that is tried.
const COMPARED: usize = 1 << 16;
const NARROWEST: usize = 8;
const WIDEST: usize = 2048;

/// What a stretch of bytes most likely is as a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Likely
{
    pub kind: PixelKind,
    pub width: usize,
}

/// How different each byte is from the one `step` bytes behind it, in the middle.
fn difference(bytes: &[u8], step: usize) -> Option<f64>
{
    let behind = bytes.get(step..).filter(|behind| return !behind.is_empty())?;
    let count = behind.len().min(COMPARED);
    let sum: u64 = bytes.iter().zip(behind).take(count).map(|(own, behind)| return u64::from(own.abs_diff(*behind))).sum();
    #[expect(clippy::cast_precision_loss, reason = "a mean is not exact anyway")]
    return Some(sum as f64 / count as f64);
}

/// How many bytes belong together, from one to four: so many bytes on, the same part of the next dot stands.
fn likely_group(bytes: &[u8]) -> usize
{
    let tried: Vec<(usize, f64)> = (1..=4).filter_map(|step| return Some((step, difference(bytes, step)?))).collect();
    let least = tried.iter().map(|(_, own)| return *own).fold(f64::MAX, f64::min);
    let most = tried.iter().map(|(_, own)| return *own).fold(0.0, f64::max);
    if least > most * 0.6
    {
        return 1;
    }
    // Two groups on is nearly as good as one, and the smallest is the one.
    return tried.iter().find(|(_, own)| return *own <= least + (most - least) * 0.25).map_or(1, |(step, _)| return *step);
}

/// The width at which the rows are most alike, one below the other. In a picture and in a table the byte right
/// below another is close to it; at every other width it is not. Nothing when no width stands out. Bytes that are
/// taken for one dot each, but come in groups, are taken for dots of so many bytes.
#[must_use]
pub fn likely_picture(bytes: &[u8], kind: PixelKind) -> Option<Likely>
{
    let kind = match (kind, likely_group(bytes))
    {
        (PixelKind::Grey, 2) => PixelKind::Rgb565,
        (PixelKind::Grey, 3) => PixelKind::Bgr,
        (PixelKind::Grey, 4) => PixelKind::Bgra,
        _ => kind,
    };
    let steps = (NARROWEST..=WIDEST).filter(|width| return kind.row_bytes(*width).saturating_mul(4) <= bytes.len());
    let tried: Vec<(usize, f64)> = steps.filter_map(|width| return Some((width, difference(bytes, kind.row_bytes(width))?))).collect();
    #[expect(clippy::cast_precision_loss, reason = "a mean is not exact anyway")]
    let usual = tried.iter().map(|(_, own)| return own).sum::<f64>() / tried.len().max(1) as f64;
    // A few dots on, a soft picture is still much the same. That has to be over before a row can end.
    let far: Vec<(usize, f64)> = tried.into_iter().skip_while(|(_, own)| return *own < usual).collect();
    let least = far.iter().map(|(_, own)| return *own).fold(f64::MAX, f64::min);
    if usual <= 0.0 || least > usual * 0.8
    {
        return None;
    }
    // Twice the width is as good as the width itself, so the narrowest good ones are taken. In a soft picture the
    // widths right beside the best one are good as well.
    let good = least + (usual - least) * 0.1;
    let narrowest = far.iter().skip_while(|(_, own)| return *own > good).take_while(|(_, own)| return *own <= good);
    let best = narrowest.min_by(|(_, first), (_, second)| return first.total_cmp(second));
    return best.map(|(width, _)| return Likely { kind, width: *width });
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    #[test]
    fn each_kind_has_its_own_colours()
    {
        let of = |kind: PixelKind, bytes: &[u8]| return kind.dots(bytes, 1)[0];
        assert_eq!(of(PixelKind::Grey, &[7]), [7, 7, 7, 255]);
        assert_eq!(of(PixelKind::Rgb, &[1, 2, 3]), [1, 2, 3, 255]);
        assert_eq!(of(PixelKind::Bgr, &[1, 2, 3]), [3, 2, 1, 255]);
        assert_eq!(of(PixelKind::Bgra, &[1, 2, 3, 4]), [3, 2, 1, 4]);
        assert_eq!(of(PixelKind::Rgb565, &0xF800_u16.to_le_bytes()), [255, 0, 0, 255]);
        assert_eq!(of(PixelKind::Rgb565, &0x07E0_u16.to_le_bytes()), [0, 255, 0, 255]);
        assert_eq!(of(PixelKind::Argb1555, &0x801F_u16.to_le_bytes()), [0, 0, 255, 255]);
        assert_eq!(of(PixelKind::Argb1555, &0x7FFF_u16.to_le_bytes()), [255, 255, 255, 0]);
        let bits: Vec<u8> = PixelKind::Bit.dots(&[0b1010_0000], 4).iter().map(|dot| return dot[0]).collect();
        assert_eq!(bits, [255, 0, 255, 0]);
        for kind in PixelKind::ALL
        {
            assert_eq!(PixelKind::from_id(kind.id()), Some(kind));
        }
    }

    #[test]
    fn a_row_that_is_not_whole_is_filled_up()
    {
        assert_eq!(PixelKind::Rgb.dots(&[9; 7], 2), [[9, 9, 9, 255], [9, 9, 9, 255], [0; 4], [0; 4]]);
        assert_eq!(PixelKind::Grey.dots(&[], 5), Vec::<[u8; 4]>::new());
        assert_eq!(PixelKind::Bit.dots(&[0xFF, 0xFF], 12).len(), 12);
    }

    #[test]
    fn a_dot_leads_back_to_its_byte()
    {
        assert_eq!(PixelKind::Rgba.byte_of(10, 3, 2), 2 * 40 + 12);
        assert_eq!(PixelKind::Bit.byte_of(12, 9, 1), 2 + 1);
        assert_eq!(PixelKind::Grey.byte_of(16, 0, 5), 80);
    }

    /// A soft picture: every dot is close to the ones around it.
    fn picture(width: usize, height: usize, bytes: usize) -> Vec<u8>
    {
        let dot = |x: usize, y: usize, own: usize| return u8::try_from((x * 150 / width + y / 2 + own * 40) % 256).expect("a byte");
        return (0..height).flat_map(|y| return (0..width).flat_map(move |x| return (0..bytes).map(move |own| return dot(x, y, own)))).collect();
    }

    #[test]
    fn the_width_of_a_picture_is_found()
    {
        let found = |bytes: &[u8], kind: PixelKind| return likely_picture(bytes, kind).map(|likely| return (likely.kind, likely.width));
        assert_eq!(found(&picture(100, 60, 1), PixelKind::Grey), Some((PixelKind::Grey, 100)));
        assert_eq!(found(&picture(64, 64, 3), PixelKind::Rgb), Some((PixelKind::Rgb, 64)));
        assert_eq!(found(&picture(37, 80, 4), PixelKind::Bgra), Some((PixelKind::Bgra, 37)));
        // Seen byte by byte, the dots of three and four bytes are found out as well.
        assert_eq!(found(&picture(64, 64, 3), PixelKind::Grey), Some((PixelKind::Bgr, 64)));
        assert_eq!(found(&picture(128, 64, 4), PixelKind::Grey), Some((PixelKind::Bgra, 128)));
        // A head before the picture does not matter.
        assert_eq!(found(&[&[0; 70][..], &picture(64, 64, 3)].concat(), PixelKind::Grey), Some((PixelKind::Bgr, 64)));
    }

    #[test]
    fn where_no_width_stands_out_none_is_told()
    {
        // Every byte has nothing to do with the others.
        let mut state = 1_u32;
        let noise: Vec<u8> = (0..20_000).map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            return u8::try_from(state >> 24).expect("a byte");
        }).collect();
        assert_eq!(likely_picture(&noise, PixelKind::Grey), None);
        assert_eq!(likely_picture(&[0; 5000], PixelKind::Grey), None);
        assert_eq!(likely_picture(&[1, 2, 3], PixelKind::Grey), None);
    }
}
