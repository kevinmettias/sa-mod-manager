//! Everything that stands in the world, without the shapes themselves.

use crate::bytes::{FORM, LINKED_FORM, NUMBER_BYTES, Reader, Writer};

const TURN_NUMBERS: usize = 4;
/// Three texts or lists by their lengths, and a middle with its reach.
const LEAST_MODEL: usize = 6 * NUMBER_BYTES;
const PLACED_BYTES: usize = (1 + 3 + TURN_NUMBERS) * NUMBER_BYTES;
/// The same with its scale, its simple version and the distance at which that gives way.
const LINKED_BYTES: usize = PLACED_BYTES + 4 * NUMBER_BYTES;
/// What stands in the place of a simple version where there is none.
const NO_SIMPLE: u32 = u32::MAX;
/// A simple version has a simpler one, and so on, at most so many times.
const MOST_LEVELS: usize = 16;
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
    /// How many times its own size it is, along the ground and upwards.
    pub scale: [f32; 2],
    /// The simple version that a game shows in its place from afar, by its number in
    /// [`World::far`]. That one can have a simpler one in the same way.
    pub simple: Option<u32>,
    /// Of a simple version: from how near, in metres, a game shows what it stands for.
    pub gives_way: f32,
}

impl Default for Placed
{
    fn default() -> Self
    {
        return Self { model: 0, place: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 2], simple: None, gives_way: 0.0 };
    }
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
    /// Simple versions of large things, which a game shows from afar. Where no thing names
    /// its own, one stands where the thing itself does, and can have what that lacks, as a
    /// roof that nobody was meant to see. Where things do, it stands for all that name it.
    pub far: Vec<Placed>,
    pub water: Vec<WaterFace>,
}

impl Placed
{
    /// The same without its simple version, for another list than the one that is numbered.
    #[must_use]
    pub fn alone(&self) -> Self
    {
        return Self { simple: None, ..*self };
    }

    /// Where a point of the model lies in the world.
    #[must_use]
    pub fn in_world(&self, point: [f32; 3]) -> [f32; 3]
    {
        let [along, upward] = self.scale;
        let [x, y, z] = self.turned([point[0] * along, point[1] * along, point[2] * upward]);
        let [left, front, up] = self.place;
        return [x + left, y + front, z + up];
    }

    /// How far something of the model reaches in the world that reaches `reach` in its own
    /// metres.
    #[must_use]
    pub fn reaching(&self, reach: f32) -> f32
    {
        return reach * self.scale[0].max(self.scale[1]);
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
    /// Whether its things name their simple versions.
    #[must_use]
    pub fn is_linked(&self) -> bool
    {
        return self.placed.iter().chain(&self.far).any(|placed| return placed.simple.is_some());
    }

    /// The simple versions that stand for things themselves, and not for other simple ones.
    /// All of them lie over each other, so a picture from above shows only these.
    #[must_use]
    pub fn closest_simple(&self) -> Vec<Placed>
    {
        return self.far.iter().zip(self.are_closest()).filter(|(_, closest)| return *closest).map(|(placed, _)| return placed.alone()).collect();
    }

    fn are_closest(&self) -> Vec<bool>
    {
        let mut are_closest = vec![true; self.far.len()];
        for simple in self.far.iter().filter_map(|placed| return usize::try_from(placed.simple?).ok())
        {
            if let Some(closest) = are_closest.get_mut(simple)
            {
                *closest = false;
            }
        }
        return are_closest;
    }

    /// Things whose simple version stands for other simple ones as well, so that it is not
    /// among the closest: a game can leave out a level where there is little to simplify.
    fn without_closest(&self) -> impl Iterator<Item = Placed>
    {
        let are_closest = self.are_closest();
        let has_closest = move |placed: &&Placed| return placed.simple.and_then(|simple| return usize::try_from(simple).ok()).is_none_or(|simple| return are_closest.get(simple) != Some(&false));
        return self.placed.iter().filter(move |placed| return !has_closest(placed)).map(Placed::alone);
    }

    /// The world as it is seen from afar: the simple versions of things and what has none.
    /// `None` when everything in it is seen from everywhere.
    #[must_use]
    pub fn from_afar(&self) -> Option<Self>
    {
        let near_only = usize::try_from(self.near_only).ok().filter(|count| return *count > 0)?;
        let lasting = self.placed.get(near_only..).unwrap_or_default();
        return Some(Self {
            models: self.models.clone(),
            placed: self.closest_simple().into_iter().chain(self.without_closest()).chain(lasting.iter().map(Placed::alone)).collect(),
            near_only: 0,
            far: Vec::new(),
            water: self.water.clone(),
        });
    }

    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8>
    {
        // A world without any of what came later is written as before, for an older program.
        let is_plain = |placed: &Placed| return placed.simple.is_none() && placed.scale.map(f32::to_bits) == [1.0_f32.to_bits(); 2] && placed.gives_way == 0.0;
        let form = if self.placed.iter().chain(&self.far).all(is_plain) { FORM } else { LINKED_FORM };
        let mut writer = Writer::of_form(form);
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
                if form == LINKED_FORM
                {
                    writer.floats(&placed.scale);
                    writer.number(placed.simple.unwrap_or(NO_SIMPLE));
                    writer.floats(&[placed.gives_way]);
                }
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
    /// something is of a model or has a simple version that is not there.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String>
    {
        let world = Self::read(bytes).ok_or_else(|| return "the list of the world is cut short or of another form".to_string())?;
        let models = u32::try_from(world.models.len()).unwrap_or(u32::MAX);
        if world.placed.iter().chain(&world.far).any(|placed| return placed.model >= models)
        {
            return Err("a thing in the world is of a model that is not there".to_string());
        }
        if !world.placed.iter().chain(&world.far).all(|placed| return world.leads_to_an_end(placed))
        {
            return Err("a thing in the world has a simple version that is not there".to_string());
        }
        return Ok(world);
    }

    /// Whether the simple versions of a thing are all there, and come to an end.
    fn leads_to_an_end(&self, placed: &Placed) -> bool
    {
        let mut next = placed.simple;
        for _ in 0..MOST_LEVELS
        {
            let Some(simple) = next else
            {
                return true;
            };
            let Some(placed) = usize::try_from(simple).ok().and_then(|simple| return self.far.get(simple)) else
            {
                return false;
            };
            next = placed.simple;
        }
        return next.is_none();
    }

    fn read(bytes: &[u8]) -> Option<Self>
    {
        let (mut reader, form) = Reader::of_form(bytes, &[FORM, LINKED_FORM])?;
        let is_linked = form == LINKED_FORM;
        let mut world = Self::default();
        for _ in 0..reader.count(LEAST_MODEL)?
        {
            let (shape, textures) = (reader.text()?, reader.text()?);
            let (middle, [reach]) = (reader.floats()?, reader.floats()?);
            world.models.push(Model { shape, textures, middle, reach });
        }
        for list in [&mut world.placed, &mut world.far]
        {
            for _ in 0..reader.count(if is_linked { LINKED_BYTES } else { PLACED_BYTES })?
            {
                let mut placed = Placed { model: reader.number()?, place: reader.floats()?, turn: reader.floats()?, ..Placed::default() };
                if is_linked
                {
                    placed.scale = reader.floats()?;
                    placed.simple = Some(reader.number()?).filter(|simple| return *simple != NO_SIMPLE);
                    [placed.gives_way] = reader.floats()?;
                }
                list.push(placed);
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
