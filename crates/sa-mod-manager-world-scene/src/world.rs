//! Everything that stands in the world, without the shapes themselves.

use crate::bytes::{NUMBER_BYTES, Reader, Writer};

const TURN_NUMBERS: usize = 4;
/// Three texts or lists by their lengths, and a middle with its reach.
const LEAST_MODEL: usize = 6 * NUMBER_BYTES;
const PLACED_BYTES: usize = (1 + 3 + TURN_NUMBERS) * NUMBER_BYTES;
const WATER_BYTES: usize = 9 * NUMBER_BYTES;

/// Something that stands in the world once or many times.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model
{
    /// Where its shape is, in words only the package's module has to understand.
    pub shape: String,
    /// Where its textures are, in words of the same kind. Several places are set apart by
    /// blanks, and the first one that has a texture is the one it is taken from.
    pub textures: String,
    /// The middle of a ball around it, from its own origin, and how far that reaches.
    pub middle: [f32; 3],
    pub reach: f32,
}

/// One thing in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed
{
    /// Which of the models of the world it is.
    pub model: u32,
    pub place: [f32; 3],
    /// How it is turned: a quaternion with its real part last.
    pub turn: [f32; TURN_NUMBERS],
}

/// A triangle of standing water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterFace
{
    pub corners: [[f32; 3]; 3],
}

/// What a game's world is made of. The third number of a place is its height.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct World
{
    pub models: Vec<Model>,
    pub placed: Vec<Placed>,
    /// So many of the first of `placed` are only seen from close by. From afar a game shows
    /// what `far` has in their place, or nothing where they are small.
    pub near_only: u32,
    /// Simple versions of large things, which a game shows from afar. They can have what
    /// the thing itself lacks, as a roof that nobody was meant to see.
    pub far: Vec<Placed>,
    pub water: Vec<WaterFace>,
}

impl Placed
{
    /// Where a point of the model lies in the world.
    #[must_use]
    pub fn in_world(&self, point: [f32; 3]) -> [f32; 3]
    {
        let [x, y, z] = self.turned(point);
        let [left, front, up] = self.place;
        return [x + left, y + front, z + up];
    }

    /// Where a direction of the model points to in the world.
    #[must_use]
    pub fn turned(&self, [x, y, z]: [f32; 3]) -> [f32; 3]
    {
        let [a, b, c, real] = self.turn;
        // Twice the cross product of the quaternion's own direction and the point.
        let first = [2.0 * (b * z - c * y), 2.0 * (c * x - a * z), 2.0 * (a * y - b * x)];
        let [p, q, r] = first;
        return [x + real * p + (b * r - c * q), y + real * q + (c * p - a * r), z + real * r + (a * q - b * p)];
    }
}

impl World
{
    /// The world as it is seen from afar: the simple versions of things and what has none.
    /// `None` when everything in it is seen from everywhere.
    #[must_use]
    pub fn from_afar(&self) -> Option<Self>
    {
        let near_only = usize::try_from(self.near_only).ok().filter(|count| return *count > 0)?;
        let lasting = self.placed.get(near_only..).unwrap_or_default();
        return Some(Self {
            models: self.models.clone(),
            placed: self.far.iter().chain(lasting).copied().collect(),
            near_only: 0,
            far: Vec::new(),
            water: self.water.clone(),
        });
    }

    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8>
    {
        let mut writer = Writer::with_form();
        writer.count(self.models.len());
        for model in &self.models
        {
            writer.text(&model.shape);
            writer.text(&model.textures);
            writer.floats(&model.middle);
            writer.floats(&[model.reach]);
        }
        for list in [&self.placed, &self.far]
        {
            writer.count(list.len());
            for placed in list
            {
                writer.number(placed.model);
                writer.floats(&placed.place);
                writer.floats(&placed.turn);
            }
        }
        writer.number(self.near_only);
        writer.count(self.water.len());
        for face in &self.water
        {
            writer.floats(face.corners.as_flattened());
        }
        return writer.bytes;
    }

    /// Read what [`Self::to_bytes`] wrote.
    ///
    /// # Errors
    ///
    /// When the bytes are cut short or of another form, something lies nowhere, or
    /// something is of a model that is not there.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String>
    {
        let world = Self::read(bytes).ok_or_else(|| return "the list of the world is cut short or of another form".to_string())?;
        let models = u32::try_from(world.models.len()).unwrap_or(u32::MAX);
        if world.placed.iter().chain(&world.far).any(|placed| return placed.model >= models)
        {
            return Err("a thing in the world is of a model that is not there".to_string());
        }
        return Ok(world);
    }

    fn read(bytes: &[u8]) -> Option<Self>
    {
        let mut reader = Reader::with_form(bytes)?;
        let mut world = Self::default();
        for _ in 0..reader.count(LEAST_MODEL)?
        {
            let (shape, textures) = (reader.text()?, reader.text()?);
            let (middle, [reach]) = (reader.floats()?, reader.floats()?);
            world.models.push(Model { shape, textures, middle, reach });
        }
        for list in [&mut world.placed, &mut world.far]
        {
            for _ in 0..reader.count(PLACED_BYTES)?
            {
                list.push(Placed { model: reader.number()?, place: reader.floats()?, turn: reader.floats()? });
            }
        }
        world.near_only = reader.number()?;
        for _ in 0..reader.count(WATER_BYTES)?
        {
            world.water.push(WaterFace { corners: [reader.floats()?, reader.floats()?, reader.floats()?] });
        }
        return reader.is_at_the_end().then_some(world);
    }
}
