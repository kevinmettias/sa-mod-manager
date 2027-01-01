//! A survey as bytes, which the program keeps and hands back. Each text is written once and
//! named by its number after that: a few thousand textures are worn by all models.

use std::collections::HashMap;

use super::{ModelAt, PartLook, Survey, TextureAt};
use crate::world_map::map_files::{Level, MapFile, MapThing, ThingKind};

/// What stands in the place of something that is not there.
const NONE: u32 = u32::MAX;
const NOT_TOLD: f32 = -1.0;

#[derive(Default)]
struct Writer
{
    bytes: Vec<u8>,
    texts: HashMap<String, u32>,
}

impl Writer
{
    fn number(&mut self, number: u32)
    {
        self.bytes.extend_from_slice(&number.to_le_bytes());
    }

    fn block(&mut self, block: u64)
    {
        self.bytes.extend_from_slice(&block.to_le_bytes());
    }

    fn floats(&mut self, floats: &[f32])
    {
        for float in floats
        {
            self.number(float.to_bits());
        }
    }

    /// A text that is new is written behind its number.
    fn text(&mut self, text: &str)
    {
        if let Some(known) = self.texts.get(text).copied()
        {
            self.number(known);
            return;
        }
        let number = count(self.texts.len());
        self.texts.insert(text.to_string(), number);
        self.number(number);
        self.number(count(text.len()));
        self.bytes.extend_from_slice(text.as_bytes());
    }

    fn list<T>(&mut self, items: &[T], mut write: impl FnMut(&mut Self, &T))
    {
        self.number(count(items.len()));
        for item in items
        {
            write(self, item);
        }
    }
}

fn count(count: usize) -> u32
{
    return u32::try_from(count).unwrap_or(NONE);
}

struct Reader<'a>
{
    rest: &'a [u8],
    texts: Vec<String>,
}

impl Reader<'_>
{
    fn exactly<const N: usize>(&mut self) -> Option<[u8; N]>
    {
        let (bytes, rest) = self.rest.split_first_chunk::<N>()?;
        self.rest = rest;
        return Some(*bytes);
    }

    fn number(&mut self) -> Option<u32>
    {
        return self.exactly().map(u32::from_le_bytes);
    }

    fn floats<const N: usize>(&mut self) -> Option<[f32; N]>
    {
        let mut floats = [0.0; N];
        for float in &mut floats
        {
            *float = f32::from_bits(self.number()?);
        }
        return Some(floats);
    }

    fn text(&mut self) -> Option<String>
    {
        let number = usize::try_from(self.number()?).ok()?;
        if number == self.texts.len()
        {
            let length = usize::try_from(self.number()?).ok()?;
            let (text, rest) = self.rest.split_at_checked(length)?;
            self.texts.push(String::from_utf8(text.to_vec()).ok()?);
            self.rest = rest;
        }
        return self.texts.get(number).cloned();
    }

    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>>
    {
        let count = usize::try_from(self.number()?).ok()?;
        // Every item has a byte at least, so a length that cannot be true is refused at once.
        return (count <= self.rest.len()).then(|| return (0..count).map(|_| return read(self)).collect())?;
    }
}

impl Survey
{
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8>
    {
        let mut writer = Writer::default();
        writer.list(&self.maps, |writer, map| {
            writer.number(map.name);
            writer.number(map.parent);
            writer.number(u32::from(map.is_asked_for));
            writer.list(&map.things, |writer, thing| {
                writer.number(thing.model);
                writer.floats(&thing.place);
                writer.floats(&thing.turn);
                writer.floats(&thing.scale);
                writer.bytes.push(match thing.level
                {
                    Level::Itself => 0,
                    Level::Alone => u8::MAX,
                    Level::Simple(level) => level,
                });
                writer.number(thing.parent.unwrap_or(NONE));
                writer.floats(&[thing.seen_from.unwrap_or(NOT_TOLD), thing.gives_way]);
            });
        });
        writer.list(&self.kinds, |writer, kind| {
            writer.number(kind.model);
            writer.floats(&[kind.seen_from]);
            writer.number(kind.hours.unwrap_or(NONE));
        });
        writer.list(&self.models, |writer, model| {
            writer.number(model.model);
            writer.text(&model.name);
            writer.block(model.block);
            writer.number(count(model.inner));
            writer.floats(&model.middle);
            writer.floats(&[model.reach]);
            writer.number(model.corners);
            writer.list(&model.parts, |writer, part| {
                writer.bytes.push(part.round);
                // The picture is one of those it names, or stands in front of them.
                let place = part.diffuse.as_ref().map(|diffuse| return part.textures.iter().position(|name| return name == diffuse));
                writer.number(match place
                {
                    None => NONE,
                    Some(place) => place.map_or(NONE - 1, count),
                });
                if let (Some(None), Some(diffuse)) = (place, &part.diffuse)
                {
                    writer.text(diffuse);
                }
                writer.list(&part.textures, |writer, name| return writer.text(name));
            });
            writer.list(&model.masks, |writer, name| return writer.text(name));
            writer.list(&model.water, |writer, face| return writer.floats(face.as_flattened()));
        });
        writer.list(&self.textures, |writer, texture| {
            writer.text(&texture.name);
            writer.block(texture.block);
            writer.number(texture.pixels);
        });
        return writer.bytes;
    }

    /// Read what [`Self::to_bytes`] wrote. `None` for anything else.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self>
    {
        let mut reader = Reader { rest: bytes, texts: Vec::new() };
        let survey = Self { maps: reader.list(map)?, kinds: reader.list(kind)?, models: reader.list(model)?, textures: reader.list(texture)? };
        return reader.rest.is_empty().then_some(survey);
    }
}

fn map(reader: &mut Reader<'_>) -> Option<MapFile>
{
    return Some(MapFile { name: reader.number()?, parent: reader.number()?, is_asked_for: reader.number()? != 0, things: reader.list(thing)? });
}

fn thing(reader: &mut Reader<'_>) -> Option<MapThing>
{
    let (model, place, turn, scale) = (reader.number()?, reader.floats()?, reader.floats()?, reader.floats()?);
    let level = match reader.exactly::<1>()?
    {
        [0] => Level::Itself,
        [u8::MAX] => Level::Alone,
        [level] => Level::Simple(level),
    };
    let parent = Some(reader.number()?).filter(|parent| return *parent != NONE);
    let [seen_from, gives_way] = reader.floats()?;
    return Some(MapThing { model, place, turn, scale, level, parent, seen_from: Some(seen_from).filter(|distance| return *distance >= 0.0), gives_way });
}

fn kind(reader: &mut Reader<'_>) -> Option<ThingKind>
{
    return Some(ThingKind { model: reader.number()?, seen_from: reader.floats::<1>()?[0], hours: Some(reader.number()?).filter(|hours| return *hours != NONE) });
}

fn model(reader: &mut Reader<'_>) -> Option<ModelAt>
{
    return Some(ModelAt {
        model: reader.number()?,
        name: reader.text()?,
        block: reader.exactly().map(u64::from_le_bytes)?,
        inner: usize::try_from(reader.number()?).ok()?,
        middle: reader.floats()?,
        reach: reader.floats::<1>()?[0],
        corners: reader.number()?,
        parts: reader.list(part)?,
        masks: reader.list(Reader::text)?,
        water: reader.list(|reader| return Some([reader.floats()?, reader.floats()?, reader.floats()?]))?,
    });
}

fn part(reader: &mut Reader<'_>) -> Option<PartLook>
{
    let [round] = reader.exactly()?;
    let place = reader.number()?;
    let alone = if place == NONE - 1 { Some(reader.text()?) } else { None };
    let textures = reader.list(Reader::text)?;
    let diffuse = alone.or_else(|| return textures.get(usize::try_from(place).ok()?).cloned());
    return Some(PartLook { diffuse, textures, round });
}

fn texture(reader: &mut Reader<'_>) -> Option<TextureAt>
{
    return Some(TextureAt { name: reader.text()?, block: reader.exactly().map(u64::from_le_bytes)?, pixels: reader.number()? });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_survey_comes_back_as_it_was()
    {
        let thing = |level: Level, parent: Option<u32>| return MapThing { model: 7, place: [1.0, 2.0, 3.0], turn: [0.0, 0.0, 0.5, 0.5], scale: [1.5, 0.5], level, parent, seen_from: parent.map(|_| return 99.0), gives_way: 12.0 };
        let look = |diffuse: Option<&str>| return PartLook { diffuse: diffuse.map(str::to_string), textures: vec!["wall".to_string(), "wall_n".to_string()], round: 2 };
        let model = ModelAt { model: 7, name: "house".to_string(), block: 1 << 33, inner: 640, middle: [1.0; 3], reach: 9.0, corners: 12, parts: vec![look(Some("wall")), look(Some("other")), look(None)], masks: vec!["mask".to_string()], water: vec![[[1.0; 3]; 3]] };
        let survey = Survey {
            maps: vec![MapFile { name: 1, parent: 2, is_asked_for: true, things: vec![thing(Level::Itself, Some(4)), thing(Level::Alone, None), thing(Level::Simple(3), None)] }],
            kinds: vec![ThingKind { model: 7, seen_from: 50.0, hours: None }, ThingKind { model: 8, seen_from: 60.0, hours: Some(127) }],
            models: vec![model.clone(), model],
            textures: vec![TextureAt { name: "wall".to_string(), block: 512, pixels: 4096 }],
        };
        let bytes = survey.to_bytes();
        assert_eq!(Survey::from_bytes(&bytes), Some(survey));
        assert!(Survey::from_bytes(bytes.get(..bytes.len() - 1).expect("some")).is_none());
        assert!(Survey::from_bytes(&[bytes, vec![0]].concat()).is_none(), "something is left over");
        assert!(Survey::from_bytes(&[0xff; 64]).is_none());
    }
}
