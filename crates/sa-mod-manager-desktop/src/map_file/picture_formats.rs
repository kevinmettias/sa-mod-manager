//! The kinds of picture files a map is written to. Both get their rows from top to bottom,
//! because a large map would fill the memory.

use std::cell::RefCell;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::{GenericImageView, Rgb};

use crate::window::{StillRows, WholeRows};

/// Of 100. Streets and names of a map stay clean with it, and a picture of the world gets
/// a tenth as large as its PNG.
const QUALITY: u8 = 92;

/// A picture that comes from top to bottom: some rows of red, green, blue and alpha at a time.
pub(super) trait PictureRows: Iterator<Item = Result<Vec<u8>, String>>
{
    /// How much of it came, 0 to 1.
    fn share(&self) -> f32;
}

impl PictureRows for WholeRows<'_>
{
    fn share(&self) -> f32
    {
        return Self::share(self);
    }
}

impl PictureRows for StillRows
{
    fn share(&self) -> f32
    {
        return Self::share(self);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PictureFormat
{
    /// Exact, and small for a drawn map.
    Png,
    /// Small for a picture of the world.
    Jpeg,
}

impl PictureFormat
{
    /// The one that a file with this name has.
    pub(super) fn of(file: &Path) -> Option<Self>
    {
        let ending = file.extension()?.to_str()?.to_ascii_lowercase();
        return match ending.as_str()
        {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            _ => None,
        };
    }

    pub(super) fn ending(self) -> &'static str
    {
        return if self == Self::Png { "png" } else { "jpg" };
    }

    /// Write all rows of a picture with these sides. `told` hears how much is written.
    pub(super) fn write(self, rows: impl PictureRows, output: &Path, sides: [u32; 2], told: &dyn Fn(f32)) -> Result<(), String>
    {
        let file = BufWriter::new(File::create(output).map_err(|err| return err.to_string())?);
        return if self == Self::Png { write_png(rows, file, sides, told) } else { write_jpeg(rows, file, sides, told) };
    }
}

fn write_png(mut rows: impl PictureRows, file: BufWriter<File>, [width, height]: [u32; 2], told: &dyn Fn(f32)) -> Result<(), String>
{
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(|err| return err.to_string())?;
    let mut written = writer.stream_writer().map_err(|err| return err.to_string())?;
    while let Some(strip) = rows.next()
    {
        written.write_all(&strip?).map_err(|err| return err.to_string())?;
        told(rows.share());
    }
    written.finish().map_err(|err| return err.to_string())?;
    // The end of the file is written here, and a full disk may show only now.
    return writer.finish().map_err(|err| return err.to_string());
}

pub(super) fn write_jpeg(rows: impl PictureRows, mut file: impl Write, sides: [u32; 2], told: &dyn Fn(f32)) -> Result<(), String>
{
    let picture = RowsInTurn { sides, at_hand: RefCell::new(AtHand { rows, told, strip: Vec::new(), top: 0, failure: None }) };
    JpegEncoder::new_with_quality(&mut file, QUALITY).encode_image(&picture).map_err(|err| return err.to_string())?;
    if let Some(reason) = picture.at_hand.into_inner().failure
    {
        return Err(reason);
    }
    return file.flush().map_err(|err| return err.to_string());
}

/// A picture for an encoder that asks for one point after the other. It goes from top to
/// bottom, so only the rows it is at are there.
struct RowsInTurn<'a, R>
{
    sides: [u32; 2],
    at_hand: RefCell<AtHand<'a, R>>,
}

struct AtHand<'a, R>
{
    rows: R,
    told: &'a dyn Fn(f32),
    strip: Vec<u8>,
    /// The row that the strip begins with.
    top: usize,
    failure: Option<String>,
}

impl<R: PictureRows> AtHand<'_, R>
{
    /// Red, green, blue and alpha of a point; none when its row could not be painted.
    fn point(&mut self, column: usize, row: usize, width: usize) -> Option<[u8; 4]>
    {
        let row_bytes = width.checked_mul(4)?;
        while self.failure.is_none() && row >= self.top.checked_add(self.strip.len().checked_div(row_bytes)?)?
        {
            self.top = self.top.checked_add(self.strip.len().checked_div(row_bytes)?)?;
            match self.rows.next()?
            {
                Ok(strip) => self.strip = strip,
                Err(reason) => self.failure = Some(reason),
            }
            (self.told)(self.rows.share());
        }
        let start = row.checked_sub(self.top)?.checked_mul(row_bytes)?.checked_add(column.checked_mul(4)?)?;
        return self.strip.get(start..)?.first_chunk().copied();
    }
}

impl<R: PictureRows> GenericImageView for RowsInTurn<'_, R>
{
    type Pixel = Rgb<u8>;

    fn dimensions(&self) -> (u32, u32)
    {
        return (self.sides[0], self.sides[1]);
    }

    fn get_pixel(&self, x: u32, y: u32) -> Rgb<u8>
    {
        let place = |at: u32| return usize::try_from(at).unwrap_or(usize::MAX);
        let mut at_hand = self.at_hand.borrow_mut();
        let Some([red, green, blue, alpha]) = at_hand.point(place(x), place(y), place(self.sides[0])) else
        {
            at_hand.failure.get_or_insert_with(|| return "a row of the picture is missing".to_string());
            return Rgb([u8::MAX; 3]);
        };
        // This kind of file knows no see-through point, so it lies on white.
        let solid = u16::from(alpha);
        let clear = u16::from(u8::MAX.saturating_sub(alpha));
        return Rgb([red, green, blue].map(|channel| {
            let mixed = u16::from(channel).saturating_mul(solid).div_euclid(255).saturating_add(clear);
            return u8::try_from(mixed).unwrap_or(u8::MAX);
        }));
    }
}
