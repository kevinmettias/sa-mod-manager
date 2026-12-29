//! How long a picture is, and how large.

use super::kinds::{Look, Measured};
use crate::block_textures::BlockKind;
use crate::pixels::PixelKind;

/// No picture of a game is wider or higher.
const LARGEST: u64 = 0x1_0000;
/// Pictures are made of parts, and this many are none any more.
const MOST_PARTS: usize = 1_000_000;

fn size_note(width: u64, height: u64) -> Option<String>
{
    return ((1..=LARGEST).contains(&width) && (1..=LARGEST).contains(&height)).then(|| return format!("{width} \u{d7} {height}"));
}

pub(super) fn png(look: &Look<'_>) -> Option<Measured>
{
    if look.bytes::<4>(12)? != *b"IHDR"
    {
        return None;
    }
    let note = size_note(look.number_be(16)?, look.number_be(20)?)?;
    let mut end = 8_u64;
    for _ in 0..MOST_PARTS
    {
        let kind = look.bytes::<4>(end.saturating_add(4))?;
        if !kind.iter().all(u8::is_ascii_alphabetic)
        {
            return None;
        }
        end = end.saturating_add(12).saturating_add(look.number_be(end)?);
        if &kind == b"IEND"
        {
            return Some(Measured::new(end, note));
        }
    }
    return None;
}

pub(super) fn jpeg(look: &Look<'_>) -> Option<Measured>
{
    let mut note = None;
    let mut at = 2_u64;
    for _ in 0..MOST_PARTS
    {
        let [mark, kind] = look.bytes::<2>(at)?;
        if mark != 0xFF
        {
            return None;
        }
        match kind
        {
            0xFF => at = at.saturating_add(1),
            0xD9 => return Some(Measured::new(at.saturating_add(2), note?)),
            0x01 | 0xD0..=0xD7 => at = at.saturating_add(2),
            _ =>
            {
                let length = u64::from(look.short_be(at.saturating_add(2))?);
                if length < 2
                {
                    return None;
                }
                if matches!(kind, 0xC0..=0xCF) && !matches!(kind, 0xC4 | 0xC8 | 0xCC)
                {
                    note = Some(size_note(u64::from(look.short_be(at.saturating_add(7))?), u64::from(look.short_be(at.saturating_add(5))?))?);
                }
                at = at.saturating_add(2).saturating_add(length);
                if kind == 0xDA
                {
                    at = behind_the_dots(look, at)?;
                }
            }
        }
    }
    return None;
}

/// The dots of a JPEG picture have no length. Behind them comes the next mark that is none of theirs.
fn behind_the_dots(look: &Look<'_>, from: u64) -> Option<u64>
{
    const AT_ONCE: usize = 1 << 16;
    let mut at = from;
    loop
    {
        let bytes = look.up_to(at, AT_ONCE);
        let is_mark = |pair: &[u8]| return matches!(pair, [0xFF, kind] if !matches!(kind, 0 | 0xD0..=0xD7 | 0xFF));
        if let Some(found) = bytes.windows(2).position(is_mark)
        {
            return at.checked_add(u64::try_from(found).ok()?);
        }
        if bytes.len() < AT_ONCE
        {
            return None;
        }
        // The two bytes of a mark may stand on both sides of the cut.
        at = at.saturating_add(u64::try_from(AT_ONCE.saturating_sub(1)).ok()?);
    }
}

pub(super) fn gif(look: &Look<'_>) -> Option<Measured>
{
    if !matches!(&look.bytes::<2>(4)?, b"7a" | b"9a")
    {
        return None;
    }
    let note = size_note(u64::from(look.short(6)?), u64::from(look.short(8)?))?;
    let colors = |flags: u8| return if flags & 0x80 == 0 { 0 } else { 3_u64 << (u32::from(flags & 7).saturating_add(1)) };
    let mut at = 13_u64.saturating_add(colors(look.byte(10)?));
    for _ in 0..MOST_PARTS
    {
        match look.byte(at)?
        {
            0x3B => return Some(Measured::new(at.saturating_add(1), note)),
            0x21 => at = at.saturating_add(2),
            0x2C => at = at.saturating_add(11).saturating_add(colors(look.byte(at.saturating_add(9))?)),
            _ => return None,
        }
        loop
        {
            let length = u64::from(look.byte(at)?);
            at = at.saturating_add(1).saturating_add(length);
            if length == 0
            {
                break;
            }
        }
    }
    return None;
}

pub(super) fn bmp(look: &Look<'_>) -> Option<Measured>
{
    let (length, dots, header) = (look.number(2)?, look.number(10)?, look.number(14)?);
    let is_header = matches!(header, 40 | 52 | 56 | 108 | 124) && look.short(26)? == 1 && matches!(look.short(28)?, 1 | 4 | 8 | 16 | 24 | 32);
    if !is_header || dots < header.saturating_add(14) || length <= dots
    {
        return None;
    }
    // A picture that begins with its upper line has a height below zero.
    let height = look.bytes(22).map(i32::from_le_bytes)?.unsigned_abs();
    return Some(Measured::new(length, size_note(look.number(18)?, u64::from(height))?));
}

/// How the dots of a texture are kept.
enum Dots
{
    /// Four by four of them in so many bytes.
    Blocks(u64),
    /// So many bits for each.
    Bits(u64),
}

pub(super) fn dds(look: &Look<'_>) -> Option<Measured>
{
    const HAS_KIND: u64 = 4;
    const IS_CUBE: u64 = 0x200;
    const HAS_DEPTH: u64 = 0x20_0000;
    if look.number(4)? != 124 || look.number(76)? != 32
    {
        return None;
    }
    let (height, width, steps, extra) = (look.number(12)?, look.number(16)?, look.number(28)?.clamp(1, 16), look.number(112)?);
    let depth = if extra & HAS_DEPTH == 0 { 1 } else { look.number(24)?.max(1) };
    let kind = look.bytes::<4>(84)?;
    let (mut header, mut pictures) = (128_u64, 1_u64);
    let (dots, name) = if look.number(80)? & HAS_KIND == 0
    {
        let bits = look.number(88)?;
        (Dots::Bits(bits), format!("{bits} bits"))
    }
    else if &kind == b"DX10"
    {
        header = 148;
        pictures = look.number(140)?.max(1);
        dots_of(look.number(128)?)?
    }
    else
    {
        let dots = match &kind
        {
            b"DXT1" | b"ATI1" | b"BC4U" | b"BC4S" => Dots::Blocks(8),
            b"DXT2" | b"DXT3" | b"DXT4" | b"DXT5" | b"ATI2" | b"BC5U" | b"BC5S" => Dots::Blocks(16),
            // Numbers with a point, for which the number of the kind stands there and not its name.
            [111, 0, 0, 0] => Dots::Bits(16),
            [112 | 114, 0, 0, 0] => Dots::Bits(32),
            [113 | 115, 0, 0, 0] => Dots::Bits(64),
            [116, 0, 0, 0] => Dots::Bits(128),
            _ => return None,
        };
        (dots, if kind.is_ascii() && kind.first() > Some(&b' ') && kind.first() != Some(&b'o') { String::from_utf8_lossy(&kind).into_owned() } else { "real numbers".to_string() })
    };
    if extra & IS_CUBE != 0
    {
        pictures = pictures.saturating_mul(u64::from((extra & 0xFC00).count_ones().max(1)));
    }
    let one: u64 = (0..steps).map(|step| {
        let side = |whole: u64| return (whole >> step).max(1);
        let flat = match dots
        {
            Dots::Blocks(bytes) => side(width).div_ceil(4).saturating_mul(side(height).div_ceil(4)).saturating_mul(bytes),
            Dots::Bits(bits) => side(width).saturating_mul(bits).div_ceil(8).saturating_mul(side(height)),
        };
        return flat.saturating_mul(side(depth));
    }).fold(0, u64::saturating_add);
    return Some(Measured::new(one.saturating_mul(pictures).saturating_add(header), format!("{}, {name}", size_note(width, height)?)));
}

/// How wide and high a picture is, and the red, green, blue and cover of each of its dots, row by row.
pub type DotsOfPicture = (usize, usize, Vec<[u8; 4]>);

/// The dots of a texture, those of its largest picture only. Nothing for a kind that is not known, such as one whose
/// colours go beyond what a screen shows.
#[must_use]
pub fn texture(bytes: &[u8]) -> Option<DotsOfPicture>
{
    const HEADER: usize = 128;
    const LONG_HEADER: usize = 148;
    let look = Look { source: &bytes, at: 0 };
    if !bytes.starts_with(b"DDS ")
    {
        return None;
    }
    if look.number(80)? & 4 == 0
    {
        return plain_texture(&look, bytes);
    }
    let (height, width) = (usize::try_from(look.number(12)?).ok()?, usize::try_from(look.number(16)?).ok()?);
    let name = look.bytes::<4>(84)?;
    let is_long = &name == b"DX10";
    let content = bytes.get(if is_long { LONG_HEADER } else { HEADER }..)?;
    let kind = match (&name, if is_long { look.number(128)? } else { 0 })
    {
        (b"DXT1", _) | (_, 70..=72) => BlockKind::Bc1,
        (b"DXT2" | b"DXT3", _) | (_, 73..=75) => BlockKind::Bc2,
        (b"DXT4" | b"DXT5", _) | (_, 76..=78) => BlockKind::Bc3,
        (b"ATI1" | b"BC4U", _) | (_, 79 | 80) => BlockKind::Bc4,
        (b"ATI2" | b"BC5U", _) | (_, 82 | 83) => BlockKind::Bc5,
        (_, 97..=99) => BlockKind::Bc7,
        (_, 27..=29) => return Some((width, height, dots_of_rows(content, PixelKind::Rgba, width, height)?)),
        (_, 87 | 90 | 91) => return Some((width, height, dots_of_rows(content, PixelKind::Bgra, width, height)?)),
        _ => return None,
    };
    return Some((width, height, kind.dots(content, width, height)?)).filter(|_| return width > 0 && height > 0);
}

fn dots_of_rows(content: &[u8], kind: PixelKind, width: usize, height: usize) -> Option<Vec<[u8; 4]>>
{
    let length = width.checked_mul(height)?.checked_mul(kind.bits())?.checked_div(8)?;
    let dots = kind.dots(content.get(..length)?, width);
    return (dots.len() == width.checked_mul(height)?).then_some(dots);
}

/// A texture that keeps its dots as they are.
fn plain_texture(look: &Look<'_>, bytes: &[u8]) -> Option<DotsOfPicture>
{
    let (height, width) = (usize::try_from(look.number(12)?).ok()?, usize::try_from(look.number(16)?).ok()?);
    // The bits that are red tell in which order the colours stand.
    let kind = match (look.number(88)?, look.number(92)?)
    {
        (32, 0xFF) => PixelKind::Rgba,
        (32, _) => PixelKind::Bgra,
        (24, 0xFF) => PixelKind::Rgb,
        (24, _) => PixelKind::Bgr,
        (16, 0xF800) => PixelKind::Rgb565,
        (16, 0x7C00) => PixelKind::Argb1555,
        (8, _) => PixelKind::Grey,
        _ => return None,
    };
    let mut dots = dots_of_rows(bytes.get(128..)?, kind, width, height)?;
    if look.number(104)? == 0
    {
        // Nothing says how much a dot covers, so the bits for that mean nothing.
        dots.iter_mut().for_each(|dot| dot[3] = u8::MAX);
    }
    return (width > 0 && height > 0).then_some((width, height, dots));
}

/// The kinds of newer textures, by their number.
fn dots_of(number: u64) -> Option<(Dots, String)>
{
    let (dots, name) = match number
    {
        2 => (Dots::Bits(128), "real numbers"),
        10 => (Dots::Bits(64), "real numbers"),
        24..=31 | 87..=93 => (Dots::Bits(32), "32 bits"),
        61 => (Dots::Bits(8), "8 bits"),
        70..=72 => (Dots::Blocks(8), "BC1"),
        73..=75 => (Dots::Blocks(16), "BC2"),
        76..=78 => (Dots::Blocks(16), "BC3"),
        79..=81 => (Dots::Blocks(8), "BC4"),
        82..=84 => (Dots::Blocks(16), "BC5"),
        94..=96 => (Dots::Blocks(16), "BC6"),
        97..=99 => (Dots::Blocks(16), "BC7"),
        _ => return None,
    };
    return Some((dots, name.to_string()));
}
