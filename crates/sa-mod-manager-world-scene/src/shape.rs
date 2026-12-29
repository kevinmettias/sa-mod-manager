//! The shape of one model: triangles with their textures' names and the light that was
//! painted onto their corners.

use crate::PackedTexture;
use crate::bytes::{NUMBER_BYTES, Reader, Writer};

const PLACE_BYTES: usize = 3 * NUMBER_BYTES;
const FACE_BYTES: usize = 4 * NUMBER_BYTES;
const SURFACE_BYTES: usize = 3 * NUMBER_BYTES;
/// A shape without anything still says so four times.
const LEAST_SHAPE: usize = 4 * NUMBER_BYTES;

/// What a triangle looks like.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Surface
{
    /// The name of its texture, empty for one of a plain colour.
    pub texture: String,
    /// Red, green, blue and how solid it is. It colours the texture too.
    pub color: [u8; 4],
    /// Nothing is seen through it, whatever its texture says about holes.
    pub is_solid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face
{
    pub corners: [u32; 3],
    /// Which of the shape's surfaces it has.
    pub surface: u32,
}

/// The corners are three lists of the same length: where each lies, which place of the
/// texture it has, and the light on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape
{
    pub places: Vec<[f32; 3]>,
    pub on_texture: Vec<[f32; 2]>,
    pub light: Vec<[u8; 4]>,
    pub surfaces: Vec<Surface>,
    pub faces: Vec<Face>,
    /// Textures that come with the shape itself. They go before others of the same name.
    pub textures: Vec<PackedTexture>,
}

impl Shape
{
    /// Put another shape beside what is there.
    pub fn add(&mut self, other: Self)
    {
        let corner = u32::try_from(self.places.len()).unwrap_or(u32::MAX);
        let surface = u32::try_from(self.surfaces.len()).unwrap_or(u32::MAX);
        self.places.extend(other.places);
        self.on_texture.extend(other.on_texture);
        self.light.extend(other.light);
        self.surfaces.extend(other.surfaces);
        self.textures.extend(other.textures);
        self.faces.extend(other.faces.into_iter().map(|face| {
            let corners = face.corners.map(|own| return own.saturating_add(corner));
            return Face { corners, surface: face.surface.saturating_add(surface) };
        }));
    }

    /// Several shapes as one block of bytes.
    #[must_use]
    pub fn all_to_bytes(shapes: &[Self]) -> Vec<u8>
    {
        let mut writer = Writer::with_form();
        writer.count(shapes.len());
        for shape in shapes
        {
            shape.write(&mut writer);
        }
        return writer.bytes;
    }

    fn write(&self, writer: &mut Writer)
    {
        writer.count(self.places.len());
        writer.floats(self.places.as_flattened());
        writer.floats(self.on_texture.as_flattened());
        writer.bytes.extend_from_slice(self.light.as_flattened());
        writer.count(self.surfaces.len());
        for surface in &self.surfaces
        {
            writer.text(&surface.texture);
            writer.bytes.extend(surface.color);
            writer.number(u32::from(surface.is_solid));
        }
        writer.count(self.faces.len());
        let numbers = self.faces.iter().flat_map(|face| {
            let [first, second, third] = face.corners;
            return [first, second, third, face.surface];
        });
        writer.numbers(self.faces.len().saturating_mul(4), numbers);
        PackedTexture::write_list(&self.textures, writer);
    }

    /// Read what [`Self::all_to_bytes`] wrote.
    ///
    /// # Errors
    ///
    /// When the bytes are cut short or of another form, or a triangle names a corner or
    /// a surface that its shape does not have.
    pub fn all_from_bytes(bytes: &[u8]) -> Result<Vec<Self>, String>
    {
        let shapes = Self::read_all(bytes).ok_or_else(|| return "the shapes are cut short or of another form".to_string())?;
        if !shapes.iter().all(Self::is_whole)
        {
            return Err("a triangle names a corner or a surface that is not there".to_string());
        }
        return Ok(shapes);
    }

    fn read_all(bytes: &[u8]) -> Option<Vec<Self>>
    {
        let mut reader = Reader::with_form(bytes)?;
        let shapes: Option<Vec<Self>> = (0..reader.count(LEAST_SHAPE)?).map(|_| return Self::read(&mut reader)).collect();
        return shapes.filter(|_| return reader.is_at_the_end());
    }

    fn read(reader: &mut Reader<'_>) -> Option<Self>
    {
        let corners = reader.count(PLACE_BYTES)?;
        let places = (0..corners).map(|_| return reader.floats()).collect::<Option<_>>()?;
        let on_texture = (0..corners).map(|_| return reader.floats()).collect::<Option<_>>()?;
        let light = (0..corners).map(|_| return reader.exactly()).collect::<Option<_>>()?;
        let mut surfaces = Vec::new();
        for _ in 0..reader.count(SURFACE_BYTES)?
        {
            surfaces.push(Surface { texture: reader.text()?, color: reader.exactly()?, is_solid: reader.number()? != 0 });
        }
        let mut faces = Vec::new();
        for _ in 0..reader.count(FACE_BYTES)?
        {
            faces.push(Face { corners: [reader.number()?, reader.number()?, reader.number()?], surface: reader.number()? });
        }
        return Some(Self { places, on_texture, light, surfaces, faces, textures: PackedTexture::read_list(reader)? });
    }

    /// Whether every triangle has its corners and its surface.
    fn is_whole(&self) -> bool
    {
        let corners = u32::try_from(self.places.len()).unwrap_or(u32::MAX);
        let surfaces = u32::try_from(self.surfaces.len()).unwrap_or(u32::MAX);
        return self.faces.iter().all(|face| return face.surface < surfaces && face.corners.iter().all(|corner| return *corner < corners));
    }
}
