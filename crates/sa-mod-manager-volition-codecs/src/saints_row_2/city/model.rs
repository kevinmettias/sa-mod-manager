//! The model of one part of the city, a pair of files: `.chunk_pc` says what stands
//! where and what it is made of, and `.g_chunk_pc` has the corners of its triangles.
//!
//! Which byte means what is known from the format description that Moeyh Maeyhem
//! published; `docs/formats/saints-row-2-packfiles.md` names it and says what was
//! checked against the game's own files.

use super::reader::{POINT_BYTES, Reader, point_at};

const MAGIC: u32 = 0xbbca_ca12;
/// From the start of the file to the number of its objects.
const COUNTS_AT: usize = 0x94;
/// From there to the names of its textures.
const HEADER_REST: usize = 104;
const ALIGNMENT: usize = 16;
/// The kind of a vertex header whose corners are for bumping into things.
const COLLISION_HEADER: u16 = 7;
/// Every material names this many textures, of which the first is what it looks like.
const TEXTURE_SLOTS: usize = 16;
const NO_TEXTURE: u16 = u16::MAX;
const INDEX_BYTES: usize = 2;

/// What stands in one part of the city.
#[derive(Debug, Default)]
pub(super) struct CityModel<'file>
{
    pub(super) textures: Vec<&'file str>,
    /// The first texture of each material, by its number.
    pub(super) materials: Vec<Option<u16>>,
    /// The program that draws each material, by the number the game knows it by.
    shaders: Vec<u32>,
    pub(super) objects: Vec<Object<'file>>,
    placings: Vec<Placing>,
    models: Vec<Vec<Piece>>,
    buffers: Vec<CornerBuffer>,
    /// Where the numbers of the corners begin in the other file.
    indices_at: usize,
}

/// One thing in the city, from its least to its greatest corner.
#[derive(Debug)]
pub(super) struct Object<'file>
{
    pub(super) name: &'file str,
    pub(super) least: [f32; 3],
    pub(super) greatest: [f32; 3],
    placing: usize,
}

/// Where a model stands and how it is turned.
#[derive(Debug)]
struct Placing
{
    place: [f32; 3],
    axes: [[f32; 3]; 3],
    model: usize,
}

/// The triangles of a model that are of one material: a strip, in which every corner
/// makes a triangle with the two before it.
#[derive(Debug)]
pub(super) struct Piece
{
    pub(super) material: usize,
    buffer: usize,
    first_index: usize,
    first_corner: usize,
    count: usize,
}

#[derive(Debug)]
struct CornerBuffer
{
    at: usize,
    /// The bytes of one corner; its place is the first of them.
    each: usize,
    /// Where in them its place on the texture is, for corners that have one.
    on_texture: Option<usize>,
}

/// The corners of a strip where they lie in the file, and in which order.
pub(super) struct RawStrip<'model>
{
    placing: &'model Placing,
    buffer: &'model CornerBuffer,
    own: &'model [u8],
    indices: &'model [[u8; INDEX_BYTES]],
}

/// Places on a texture are kept in so many parts of it.
const TEXTURE_PARTS: f32 = 1024.0;

impl<'file> CityModel<'file>
{
    pub(super) fn read(file: &'file [u8]) -> Result<Self, String>
    {
        let mut reader = Reader::new(file);
        if reader.u32()? != MAGIC
        {
            return Err("it is not a part of the city".to_string());
        }
        reader.skip(COUNTS_AT.saturating_sub(4), 1)?;
        let objects = reader.count()?;
        reader.skip(HEADER_REST, 1)?;
        let mut model = Self::default();
        let textures = reader.count()?;
        reader.skip(textures, 4)?;
        for _ in 0..textures
        {
            model.textures.push(reader.text()?);
        }
        reader.align(ALIGNMENT);
        let models = reader.count()?;
        let headers = model.read_placings(&mut reader, models)?;
        skip_collisions(&mut reader)?;
        model.read_buffers(&mut reader, headers)?;
        model.read_materials(&mut reader)?;
        for _ in 0..models
        {
            model.models.push(read_model(&mut reader)?);
        }
        model.read_objects(&mut reader, objects)?;
        return Ok(model);
    }

    /// Where everything stands. Returns how many vertex headers there are.
    fn read_placings(&mut self, reader: &mut Reader<'file>, models: usize) -> Result<usize, String>
    {
        let placings = reader.count()?;
        let headers = reader.count()?;
        let (third, fourth) = (reader.count()?, reader.count()?);
        reader.align(ALIGNMENT);
        reader.skip(models, 24)?;
        reader.align(ALIGNMENT);
        for _ in 0..placings
        {
            let place = reader.point()?;
            let axes = [reader.point()?, reader.point()?, reader.point()?];
            reader.skip(40, 1)?;
            let model = reader.count()?;
            reader.skip(4, 1)?;
            self.placings.push(Placing { place, axes, model });
        }
        reader.align(ALIGNMENT);
        reader.skip(third, 100)?;
        reader.align(ALIGNMENT);
        reader.skip(fourth, 52)?;
        reader.align(ALIGNMENT);
        return Ok(headers);
    }

    /// The corners that are drawn are in the other file, one buffer after the other,
    /// and the numbers of the corners come after the last of them.
    fn read_buffers(&mut self, reader: &mut Reader<'file>, headers: usize) -> Result<(), String>
    {
        let mut kinds = Vec::new();
        for _ in 0..headers
        {
            let (kind, buffers, indices) = (reader.u16()?, reader.u16()?, reader.count()?);
            reader.skip(12, 1)?;
            kinds.push((kind, buffers, indices));
        }
        let mut buffers = Vec::new();
        for (_, count, _) in &kinds
        {
            let mut own = Vec::new();
            for _ in 0..*count
            {
                // How many directions a corner has, each in two bytes, and how many places
                // on textures.
                let [directions, on_textures] = reader.u16()?.to_le_bytes().map(usize::from);
                let each = usize::from(reader.u16()?);
                let on_texture = (on_textures > 0).then(|| return POINT_BYTES.saturating_add(directions.saturating_mul(2)));
                own.push((each, reader.count()?, on_texture));
                reader.skip(8, 1)?;
            }
            buffers.push(own);
        }
        reader.align(ALIGNMENT);
        for ((kind, _, indices), own) in kinds.into_iter().zip(buffers)
        {
            if kind == COLLISION_HEADER
            {
                reader.skip(own.first().map_or(0, |(_, count, _)| return *count), 12)?;
                reader.align(ALIGNMENT);
                reader.skip(indices, INDEX_BYTES)?;
                reader.align(ALIGNMENT);
                continue;
            }
            if !self.buffers.is_empty()
            {
                return Err("it has more than one set of corners".to_string());
            }
            let mut at = 0usize;
            for (each, count, on_texture) in own
            {
                self.buffers.push(CornerBuffer { at, each, on_texture });
                at = at.saturating_add(each.saturating_mul(count)).checked_next_multiple_of(ALIGNMENT).unwrap_or(usize::MAX);
            }
            self.indices_at = at;
        }
        return Ok(());
    }

    fn read_materials(&mut self, reader: &mut Reader<'file>) -> Result<(), String>
    {
        let materials = reader.count()?;
        reader.align(ALIGNMENT);
        let numbers = reader.count()?;
        reader.skip(8, 1)?;
        let extras = reader.count()?;
        reader.skip(4, 1)?;
        let mut constants = Vec::new();
        for _ in 0..materials
        {
            self.shaders.push(reader.u32()?);
            reader.skip(8, 1)?;
            constants.push(usize::from(reader.u16()?));
            reader.skip(10, 1)?;
        }
        for count in constants
        {
            reader.skip(count, 6)?;
            reader.align(4);
        }
        reader.skip(materials, 16)?;
        reader.align(ALIGNMENT);
        reader.skip(numbers, 4)?;
        for _ in 0..materials
        {
            let mut textures = [NO_TEXTURE; TEXTURE_SLOTS];
            for texture in &mut textures
            {
                *texture = reader.u16()?;
                reader.skip(2, 1)?;
            }
            self.materials.push(textures.into_iter().find(|texture| return *texture != NO_TEXTURE));
        }
        let mut more = 0usize;
        for _ in 0..extras
        {
            reader.skip(8, 1)?;
            more = more.saturating_add(usize::from(reader.u16()?));
            reader.skip(6, 1)?;
        }
        return reader.skip(more, 4);
    }

    fn read_objects(&mut self, reader: &mut Reader<'file>, count: usize) -> Result<(), String>
    {
        let mut objects = Vec::new();
        for _ in 0..count
        {
            let least = reader.point()?;
            reader.skip(4, 1)?;
            let greatest = reader.point()?;
            reader.skip(36, 1)?;
            let placing = reader.count()?;
            reader.skip(12, 1)?;
            objects.push(Object { name: "", least, greatest, placing });
        }
        for object in &mut objects
        {
            object.name = reader.text()?;
        }
        self.objects = objects;
        return Ok(());
    }

    /// The pieces an object is made of.
    pub(super) fn pieces(&self, object: &Object<'_>) -> &[Piece]
    {
        let placing = self.placings.get(object.placing);
        return placing.and_then(|placing| return self.models.get(placing.model)).map_or(&[], Vec::as_slice);
    }

    /// The texture a piece looks like; none for one that is not seen as it is, such as
    /// a shadow.
    pub(super) fn texture_of(&self, piece: &Piece) -> Option<usize>
    {
        return self.materials.get(piece.material).copied().flatten().map(usize::from);
    }

    /// The number of the program that draws a piece.
    pub(super) fn shader_of(&self, piece: &Piece) -> Option<u32>
    {
        return self.shaders.get(piece.material).copied();
    }

    /// The strip of a piece as it is in the files; none when they do not have it.
    pub(super) fn raw_strip<'model>(&'model self, object: &Object<'_>, piece: &Piece, corners: &'model [u8]) -> Option<RawStrip<'model>>
    {
        let placing = self.placings.get(object.placing)?;
        let buffer = self.buffers.get(piece.buffer)?;
        let own = corners.get(buffer.at.checked_add(piece.first_corner.checked_mul(buffer.each)?)?..)?;
        return Some(RawStrip { placing, buffer, own, indices: self.indices_of(piece, corners)? });
    }

    fn indices_of<'model>(&self, piece: &Piece, corners: &'model [u8]) -> Option<&'model [[u8; INDEX_BYTES]]>
    {
        let from = self.indices_at.checked_add(piece.first_index.checked_mul(INDEX_BYTES)?)?;
        return Some(corners.get(from..from.checked_add(piece.count.checked_mul(INDEX_BYTES)?)?)?.as_chunks::<INDEX_BYTES>().0);
    }

    /// The corners of a piece in the world, in the order of its strip. `corners` is the
    /// other file; none when it does not have them.
    pub(super) fn strip<'model>(&'model self, object: &Object<'_>, piece: &Piece, corners: &'model [u8])
    -> Option<impl Iterator<Item = Option<[f32; 3]>> + use<'model>>
    {
        let placing = self.placings.get(object.placing)?;
        let buffer = self.buffers.get(piece.buffer)?;
        let indices = self.indices_of(piece, corners)?;
        let own = corners.get(buffer.at.checked_add(piece.first_corner.checked_mul(buffer.each)?)?..)?;
        return Some(indices.iter().map(move |index| {
            let at = usize::from(u16::from_le_bytes(*index)).checked_mul(buffer.each)?;
            return Some(placing.in_the_world(point_at(own.get(at..)?)?));
        }));
    }
}

impl RawStrip<'_>
{
    /// The number of each corner of the strip, one after the other.
    pub(super) fn numbers(&self) -> impl Iterator<Item = u16>
    {
        return self.indices.iter().map(|index| return u16::from_le_bytes(*index));
    }

    fn corner(&self, number: u16) -> Option<&[u8]>
    {
        return self.own.get(usize::from(number).checked_mul(self.buffer.each)?..)?.get(..self.buffer.each);
    }

    /// The place of a corner beside the others, not yet in the world: that is enough to know
    /// how large a triangle is.
    pub(super) fn place(&self, number: u16) -> Option<[f32; 3]>
    {
        return point_at(self.corner(number)?);
    }

    /// Where it is on its texture, in whole textures.
    pub(super) fn on_texture(&self, number: u16) -> [f32; 2]
    {
        let bytes = self.corner(number).and_then(|corner| return corner.get(self.buffer.on_texture?..)?.first_chunk::<4>());
        return bytes.map_or([0.0; 2], |[a, b, c, d]| return [[*a, *b], [*c, *d]].map(|part| return f32::from(i16::from_le_bytes(part)) / TEXTURE_PARTS));
    }

    pub(super) fn in_the_world(&self, place: [f32; 3]) -> [f32; 3]
    {
        return self.placing.in_the_world(place);
    }
}

impl Placing
{
    fn in_the_world(&self, [x, y, z]: [f32; 3]) -> [f32; 3]
    {
        let [across, up, along] = &self.axes;
        return [
            self.place[0] + x * across[0] + y * up[0] + z * along[0],
            self.place[1] + x * across[1] + y * up[1] + z * along[1],
            self.place[2] + x * across[2] + y * up[2] + z * along[2],
        ];
    }
}

/// What the game bumps into, in a form of its own.
fn skip_collisions(reader: &mut Reader<'_>) -> Result<(), String>
{
    for each in [12, 3, 4, 12]
    {
        let count = reader.count()?;
        reader.skip(count, each)?;
    }
    reader.align(ALIGNMENT);
    let length = reader.count()?;
    reader.align(ALIGNMENT);
    reader.skip(length, 1)?;
    reader.align(4);
    reader.skip(24, 1)?;
    reader.align(ALIGNMENT);
    return Ok(());
}

fn read_model(reader: &mut Reader<'_>) -> Result<Vec<Piece>, String>
{
    reader.skip(32, 1)?;
    let (has_pieces, has_others) = (reader.u32()? != 0, reader.u32()? != 0);
    reader.align(ALIGNMENT);
    let mut count_of = |is_there: bool| {
        if !is_there
        {
            return Ok(0);
        }
        reader.skip(2, 1)?;
        let count = reader.u16()?;
        reader.skip(12, 1)?;
        return Ok::<usize, String>(usize::from(count));
    };
    let (pieces, others) = (count_of(has_pieces)?, count_of(has_others)?);
    let mut model = Vec::new();
    for _ in 0..pieces
    {
        let (buffer, first_index, first_corner) = (reader.count()?, reader.count()?, reader.count()?);
        let (count, material) = (usize::from(reader.u16()?), usize::from(reader.u16()?));
        model.push(Piece { material, buffer, first_index, first_corner, count });
    }
    reader.skip(others, 16)?;
    return Ok(model);
}
