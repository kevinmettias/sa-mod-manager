//! Textures as the game has them packed, each in several sizes.

use crate::bytes::{NUMBER_BYTES, Reader, Writer};

/// A texture says its name, its sides, its form and how many sizes it has.
const LEAST_TEXTURE: usize = 6 * NUMBER_BYTES;

/// How the pixels are packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelForm
{
    /// Blocks of four by four pixels in 8 bytes.
    Dxt1,
    /// The same in 16 bytes, with how solid each pixel is.
    Dxt3,
    Dxt5,
    /// Four bytes a pixel: blue, green, red and how solid it is.
    Bgra,
}

impl PixelForm
{
    const ALL: [Self; 4] = [Self::Dxt1, Self::Dxt3, Self::Dxt5, Self::Bgra];

    fn number(self) -> u32
    {
        return match self
        {
            Self::Dxt1 => 1,
            Self::Dxt3 => 3,
            Self::Dxt5 => 5,
            Self::Bgra => 32,
        };
    }

    /// How many bytes a picture of this size takes. Blocks reach over its sides.
    #[must_use]
    pub fn bytes_of(self, width: u32, height: u32) -> usize
    {
        let [wide, high] = [width, height].map(|side| return usize::try_from(side).unwrap_or(usize::MAX));
        let blocks = wide.div_ceil(4).saturating_mul(high.div_ceil(4));
        return match self
        {
            Self::Dxt1 => blocks.saturating_mul(8),
            Self::Dxt3 | Self::Dxt5 => blocks.saturating_mul(16),
            Self::Bgra => wide.saturating_mul(high).saturating_mul(4),
        };
    }

    fn of_number(number: u32) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|form| return form.number() == number);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackedTexture
{
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub form: PixelForm,
    /// Whether some of it can be seen through.
    pub is_open: bool,
    /// The pixels in its own size first, and each next one half as wide and high.
    pub sizes: Vec<Vec<u8>>,
}

impl PackedTexture
{
    /// The textures of several places, in the order they were asked for.
    #[must_use]
    pub fn all_to_bytes(places: &[Vec<Self>]) -> Vec<u8>
    {
        let mut writer = Writer::with_form();
        writer.count(places.len());
        for textures in places
        {
            Self::write_list(textures, &mut writer);
        }
        return writer.bytes;
    }

    pub(crate) fn write_list(textures: &[Self], writer: &mut Writer)
    {
        writer.count(textures.len());
        for texture in textures
        {
            texture.write(writer);
        }
    }

    pub(crate) fn read_list(reader: &mut Reader<'_>) -> Option<Vec<Self>>
    {
        return (0..reader.count(LEAST_TEXTURE)?).map(|_| return Self::read(reader)).collect();
    }

    fn write(&self, writer: &mut Writer)
    {
        writer.text(&self.name);
        writer.number(self.width);
        writer.number(self.height);
        writer.number(self.form.number());
        writer.number(u32::from(self.is_open));
        writer.count(self.sizes.len());
        for size in &self.sizes
        {
            writer.block(size);
        }
    }

    /// Read what [`Self::all_to_bytes`] wrote.
    ///
    /// # Errors
    ///
    /// When the bytes are cut short or of another form.
    pub fn all_from_bytes(bytes: &[u8]) -> Result<Vec<Vec<Self>>, String>
    {
        return Self::read_all(bytes).ok_or_else(|| return "the textures are cut short or of another form".to_string());
    }

    fn read_all(bytes: &[u8]) -> Option<Vec<Vec<Self>>>
    {
        let mut reader = Reader::with_form(bytes)?;
        let mut places = Vec::new();
        for _ in 0..reader.count(NUMBER_BYTES)?
        {
            places.push(Self::read_list(&mut reader)?);
        }
        return reader.is_at_the_end().then_some(places);
    }

    fn read(reader: &mut Reader<'_>) -> Option<Self>
    {
        let name = reader.text()?;
        let (width, height) = (reader.number()?, reader.number()?);
        let form = PixelForm::of_number(reader.number()?)?;
        let is_open = reader.number()? != 0;
        let count = reader.count(NUMBER_BYTES)?;
        let sizes = (0..count).map(|_| return reader.block().map(<[u8]>::to_vec)).collect::<Option<_>>()?;
        return Some(Self { name, width, height, form, is_open, sizes });
    }
}
