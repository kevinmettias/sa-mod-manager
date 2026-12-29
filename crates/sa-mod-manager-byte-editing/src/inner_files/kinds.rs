//! How each kind of file begins, and how long it says it is.

use super::Packed;
use super::pictures::{bmp, dds, gif, jpeg, png};
use super::unpacking::{gzip, zlib};
use crate::source::ByteSource;

/// A kind of file that can be told by its first bytes.
pub(super) struct Kind
{
    pub(super) mark: &'static [u8],
    pub(super) ending: &'static str,
    pub(super) name: &'static str,
    /// Looks at the whole of it. Nothing when it only began like one.
    pub(super) measure: fn(&Look<'_>) -> Option<Measured>,
}

#[derive(Default)]
pub(super) struct Measured
{
    pub(super) length: u64,
    pub(super) note: String,
    /// Where the kind has several.
    pub(super) ending: Option<&'static str>,
    pub(super) packed: Option<Packed>,
}

impl Measured
{
    pub(super) fn new(length: u64, note: String) -> Self
    {
        return Self { length, note, ..Self::default() };
    }
}

pub(super) const KINDS: &[Kind] = &[
    Kind { mark: b"\x89PNG\r\n\x1A\n", ending: "png", name: "Picture", measure: png },
    Kind { mark: b"\xFF\xD8\xFF", ending: "jpg", name: "Picture", measure: jpeg },
    Kind { mark: b"GIF8", ending: "gif", name: "Picture", measure: gif },
    Kind { mark: b"BM", ending: "bmp", name: "Picture", measure: bmp },
    Kind { mark: b"DDS ", ending: "dds", name: "Texture", measure: dds },
    Kind { mark: b"RIFF", ending: "riff", name: "Sound or film", measure: riff },
    Kind { mark: b"OggS", ending: "ogg", name: "Sound", measure: ogg },
    Kind { mark: b"MThd", ending: "mid", name: "Music", measure: midi },
    Kind { mark: b"FSB3", ending: "fsb", name: "Sounds", measure: sound_bank },
    Kind { mark: b"FSB4", ending: "fsb", name: "Sounds", measure: sound_bank },
    Kind { mark: b"FSB5", ending: "fsb", name: "Sounds", measure: sound_bank },
    Kind { mark: b"BIK", ending: "bik", name: "Film", measure: film },
    Kind { mark: b"KB2", ending: "bk2", name: "Film", measure: film },
    Kind { mark: b"\0\x01\0\0", ending: "ttf", name: "Font", measure: font },
    Kind { mark: b"OTTO", ending: "otf", name: "Font", measure: font },
    Kind { mark: b"MZ", ending: "exe", name: "Program", measure: program },
    Kind { mark: b"PK\x03\x04", ending: "zip", name: "Archive", measure: zip },
    Kind { mark: b"7z\xBC\xAF\x27\x1C", ending: "7z", name: "Archive", measure: seven_zip },
    Kind { mark: b"MSCF\0\0\0\0", ending: "cab", name: "Archive", measure: cabinet },
    Kind { mark: b"\x1F\x8B\x08", ending: "gz", name: "Packed file", measure: gzip },
    Kind { mark: b"\x78", ending: "zlib", name: "Packed part", measure: zlib },
];

/// The bytes from the beginning of a file on that may stand there.
pub(super) struct Look<'source>
{
    pub(super) source: &'source dyn ByteSource,
    pub(super) at: u64,
}

impl Look<'_>
{
    pub(super) fn bytes<const COUNT: usize>(&self, into: u64) -> Option<[u8; COUNT]>
    {
        let mut bytes = [0; COUNT];
        let at = self.at.checked_add(into)?;
        let last = at.checked_add(u64::try_from(COUNT).ok()?)?;
        return (last <= self.source.end() && self.source.read(at, &mut bytes)).then_some(bytes);
    }

    pub(super) fn up_to(&self, into: u64, length: usize) -> Vec<u8>
    {
        return self.source.bytes_up_to(self.at.saturating_add(into), length);
    }

    pub(super) fn byte(&self, into: u64) -> Option<u8>
    {
        return self.bytes::<1>(into).map(|[byte]| return byte);
    }

    pub(super) fn short(&self, into: u64) -> Option<u16>
    {
        return self.bytes(into).map(u16::from_le_bytes);
    }

    pub(super) fn short_be(&self, into: u64) -> Option<u16>
    {
        return self.bytes(into).map(u16::from_be_bytes);
    }

    pub(super) fn number(&self, into: u64) -> Option<u64>
    {
        return self.bytes(into).map(|bytes| return u64::from(u32::from_le_bytes(bytes)));
    }

    pub(super) fn number_be(&self, into: u64) -> Option<u64>
    {
        return self.bytes(into).map(|bytes| return u64::from(u32::from_be_bytes(bytes)));
    }

    /// Where `mark` stands next, from `into` on and no further away than `reach`.
    fn next(&self, mark: &[u8], into: u64, reach: u64) -> Option<u64>
    {
        const AT_ONCE: usize = 1 << 18;
        let step = AT_ONCE.saturating_sub(mark.len());
        let mut from = into;
        while from.saturating_sub(into) < reach
        {
            let bytes = self.up_to(from, AT_ONCE);
            if bytes.len() < mark.len()
            {
                return None;
            }
            if let Some(found) = bytes.windows(mark.len()).position(|window| return window == mark)
            {
                return from.checked_add(u64::try_from(found).ok()?);
            }
            from = from.saturating_add(u64::try_from(step).ok()?);
        }
        return None;
    }
}

/// What the name of a file of this family ends in.
pub(super) fn riff_ending(first: &[u8]) -> Option<&'static str>
{
    if !first.starts_with(b"RIFF")
    {
        return None;
    }
    return match first.get(8..12)?
    {
        b"WAVE" => Some("wav"),
        b"AVI " => Some("avi"),
        b"WEBP" => Some("webp"),
        b"ACON" => Some("ani"),
        b"XWMA" => Some("xwma"),
        _ => None,
    };
}

fn riff(look: &Look<'_>) -> Option<Measured>
{
    let first = look.bytes::<12>(0)?;
    let form = first.last_chunk::<4>()?;
    if !form.iter().all(|byte| return byte.is_ascii_graphic() || *byte == b' ')
    {
        return None;
    }
    let is_sound = form == b"WAVE" && look.bytes::<4>(12)? == *b"fmt ";
    let note = if is_sound { format!("{} Hz, {}", look.number(24)?, if look.short(22)? == 1 { "mono" } else { "stereo" }) } else { String::new() };
    return Some(Measured { ending: riff_ending(&first), ..Measured::new(look.number(4)?.saturating_add(8), note) });
}

fn ogg(look: &Look<'_>) -> Option<Measured>
{
    const LAST: u8 = 4;
    let serial = look.number(14)?;
    let mut end = 0_u64;
    // A page has at most 65 kB, so this many are hours of sound.
    for _ in 0..1_000_000
    {
        let is_page = look.bytes::<5>(end).is_some_and(|mark| return mark == *b"OggS\0") && look.number(end.saturating_add(14)) == Some(serial);
        if !is_page
        {
            break;
        }
        let kind = look.byte(end.saturating_add(5))?;
        let count = usize::from(look.byte(end.saturating_add(26))?);
        let sizes = look.up_to(end.saturating_add(27), count);
        if sizes.len() < count
        {
            return None;
        }
        let size: u64 = sizes.iter().map(|size| return u64::from(*size)).sum();
        end = end.saturating_add(27).saturating_add(u64::try_from(count).ok()?).saturating_add(size);
        if kind & LAST != 0
        {
            break;
        }
    }
    let is_vorbis = look.bytes::<7>(28).is_some_and(|mark| return mark == *b"\x01vorbis");
    let note = if is_vorbis { format!("{} Hz, {}", look.number(40)?, if look.byte(39)? == 1 { "mono" } else { "stereo" }) } else { String::new() };
    return Some(Measured::new(end, note));
}

fn midi(look: &Look<'_>) -> Option<Measured>
{
    if look.number_be(4)? != 6
    {
        return None;
    }
    let mut end = 14_u64;
    for _ in 0..look.short_be(10)?
    {
        if look.bytes::<4>(end)? != *b"MTrk"
        {
            return None;
        }
        end = end.saturating_add(8).saturating_add(look.number_be(end.saturating_add(4))?);
    }
    return (end > 14).then(|| return Measured::new(end, String::new()));
}

/// Banks of the FMOD sound library, which hundreds of games use.
fn sound_bank(look: &Look<'_>) -> Option<Measured>
{
    let version = look.byte(3)?;
    let (count, sizes, header): (u64, [u64; 3], u64) = match version
    {
        b'5' => (look.number(8)?, [look.number(12)?, look.number(16)?, look.number(20)?], if look.number(4)? == 0 { 0x40 } else { 0x3C }),
        b'4' => (look.number(4)?, [look.number(8)?, look.number(12)?, 0], 0x30),
        _ => (look.number(4)?, [look.number(8)?, look.number(12)?, 0], 0x18),
    };
    if count == 0 || count > 0x10_0000 || (version == b'5' && look.number(4)? > 1)
    {
        return None;
    }
    let length = sizes.iter().fold(header, |all, size| return all.saturating_add(*size));
    return Some(Measured::new(length, format!("{count} sounds")));
}

fn film(look: &Look<'_>) -> Option<Measured>
{
    let (frames, width, height) = (look.number(8)?, look.number(20)?, look.number(24)?);
    let is_film = look.byte(3)?.is_ascii_lowercase() && frames > 0 && (1..=0x4000).contains(&width) && (1..=0x4000).contains(&height);
    return is_film.then_some(Measured::new(look.number(4)?.saturating_add(8), format!("{width} \u{d7} {height}, {frames} frames")));
}

fn font(look: &Look<'_>) -> Option<Measured>
{
    let count = look.short_be(4)?;
    if !(4..=64).contains(&count)
    {
        return None;
    }
    let mut end = 0_u64;
    let mut known = 0_usize;
    for index in 0..u64::from(count)
    {
        let at = index.saturating_mul(16).saturating_add(12);
        let tag = look.bytes::<4>(at)?;
        if !tag.iter().all(|byte| return byte.is_ascii_graphic() || *byte == b' ')
        {
            return None;
        }
        known = known.saturating_add(usize::from(matches!(&tag, b"head" | b"cmap" | b"hhea")));
        end = end.max(look.number_be(at.saturating_add(8))?.saturating_add(look.number_be(at.saturating_add(12))?));
    }
    return (known == 3).then_some(Measured::new(end, String::new()));
}

fn program(look: &Look<'_>) -> Option<Measured>
{
    let header = look.number(60)?;
    if header > 0x10_0000 || look.bytes::<4>(header)? != *b"PE\0\0"
    {
        return None;
    }
    let after = |into: u64| return header.saturating_add(into);
    let sections = after(24).saturating_add(u64::from(look.short(after(20))?));
    let mut end = 0_u64;
    for index in 0..u64::from(look.short(after(6))?)
    {
        let at = sections.saturating_add(index.saturating_mul(40));
        end = end.max(look.number(at.saturating_add(16))?.saturating_add(look.number(at.saturating_add(20))?));
    }
    // A signature stands behind the last part.
    let is_wide = look.short(after(24))? == 0x20B;
    let signature = after(if is_wide { 24 + 112 + 32 } else { 24 + 96 + 32 });
    let (at, size) = (look.number(signature)?, look.number(signature.saturating_add(4))?);
    if at >= end && at.saturating_sub(end) < 0x1000 && size > 0
    {
        end = at.saturating_add(size);
    }
    let is_library = look.short(after(22))? & 0x2000 != 0;
    let note = if is_wide { "64 bits" } else { "32 bits" };
    return Some(Measured { ending: is_library.then_some("dll"), ..Measured::new(end, note.to_string()) });
}

fn zip(look: &Look<'_>) -> Option<Measured>
{
    /// Where a file does not say how long it is, the end of the archive is looked for so far away.
    const REACH: u64 = 1 << 28;
    const SIZE_COMES_LATER: u16 = 8;
    let mut at = 0_u64;
    let mut count = 0_u64;
    loop
    {
        let field = |into: u64| return look.number(at.saturating_add(into));
        let short = |into: u64| return look.short(at.saturating_add(into)).map(u64::from);
        match &look.bytes::<4>(at)?
        {
            b"PK\x03\x04" if look.short(at.saturating_add(6))? & SIZE_COMES_LATER != 0 && field(18)? == 0 =>
            {
                at = look.next(b"PK\x01\x02", at, REACH)?;
            }
            b"PK\x03\x04" => at = [30, short(26)?, short(28)?, field(18)?].iter().fold(at, |all, part| return all.saturating_add(*part)),
            b"PK\x01\x02" =>
            {
                count = count.saturating_add(1);
                at = [46, short(28)?, short(30)?, short(32)?].iter().fold(at, |all, part| return all.saturating_add(*part));
            }
            b"PK\x05\x06" =>
            {
                let length = at.saturating_add(22).saturating_add(short(20)?);
                return Some(Measured::new(length, format!("{count} files")));
            }
            _ => return None,
        }
    }
}

fn seven_zip(look: &Look<'_>) -> Option<Measured>
{
    let far = |into: u64| return look.bytes(into).map(u64::from_le_bytes);
    return Some(Measured::new(32_u64.checked_add(far(12)?)?.checked_add(far(20)?)?, String::new()));
}

fn cabinet(look: &Look<'_>) -> Option<Measured>
{
    let count = look.short(28)?;
    return (look.bytes::<2>(24)? == [3, 1]).then_some(Measured::new(look.number(8)?, format!("{count} files")));
}
