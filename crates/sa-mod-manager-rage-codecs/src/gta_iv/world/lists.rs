//! The game's lists: which files there are, and every model with its name, its textures and
//! the ball around it.

use std::collections::HashMap;

use super::super::effective_path;
use super::super::game_text::label_hash;
use super::PLACEMENTS;
use crate::{CodecError, FileSource};

const LIST_OF_LISTS: &str = "common/data/gta.dat";
const LIST_OF_ARCHIVES: &str = "common/data/images.txt";
/// What an episode adds, in its own folder.
const CONTENT_OF_AN_EPISODE: &str = "content.dat";

/// Sections with things that stand in the world: always, at some hours, and moving ones of
/// both kinds.
const THINGS: &str = "objs";
const TIMED: &str = "tobj";
const MOVING: &str = "anim";
const TIMED_MOVING: &str = "tanm";
/// Which file of textures has more of them in another one.
const PARENTS: &str = "txdp";

/// The bit of the hour the city is seen at, noon.
const NOON: u32 = 1 << 12;

/// The files that the game's list of lists names and that are there.
pub(super) struct Lists
{
    pub(super) models: Vec<String>,
    pub(super) placements: Vec<String>,
    pub(super) archives: Vec<String>,
    pub(super) water: Option<String>,
}

impl Lists
{
    pub(super) fn find<S: FileSource>(source: &S) -> Result<Self, CodecError>
    {
        let mut lists = Self { models: Vec::new(), placements: Vec::new(), archives: Vec::new(), water: None };
        for line in text_of(source, &there(source, LIST_OF_LISTS)?)?.lines()
        {
            let mut words = line.split_whitespace();
            let (Some(kind), Some(path)) = (words.next(), words.next().and_then(in_the_folder)) else
            {
                continue;
            };
            match kind.to_ascii_uppercase().as_str()
            {
                "IDE" => lists.models.extend(effective_path(source, &path)?),
                // The list names the files as they were before the game was built.
                "IPL" => lists.placements.extend(path.strip_suffix("ipl").map(|stem| return effective_path(source, &format!("{stem}{PLACEMENTS}"))).transpose()?.flatten()),
                "WATER" => lists.water = effective_path(source, &path)?,
                _ => {}
            }
        }
        for line in text_of(source, &there(source, LIST_OF_ARCHIVES)?)?.lines()
        {
            if let Some(path) = line.split_whitespace().next().and_then(in_the_folder)
            {
                lists.archives.extend(effective_path(source, &format!("{path}.img"))?);
            }
        }
        // A place in the world names its archive, and blanks and colons divide the places.
        lists.archives.retain(|path| return !path.contains([' ', ':']));
        return Ok(lists);
    }

    /// What an episode adds to these, by the name of its folder. Its list has the paths
    /// from there.
    pub(super) fn of_episode<S: FileSource>(source: &S, folder: &str) -> Result<Self, CodecError>
    {
        let mut lists = Self { models: Vec::new(), placements: Vec::new(), archives: Vec::new(), water: None };
        for line in text_of(source, &there(source, &format!("{folder}/{CONTENT_OF_AN_EPISODE}"))?)?.lines()
        {
            let mut words = line.split_whitespace();
            let (Some(kind), Some(path)) = (words.next(), words.next().map(str::to_ascii_lowercase)) else
            {
                continue;
            };
            match (kind, path.strip_suffix("ipl"))
            {
                ("IDE" | "DELAYED_IDE", _) => lists.models.extend(effective_path(source, &format!("{folder}/{path}"))?),
                ("IPL", Some(stem)) =>
                {
                    lists.placements.extend(effective_path(source, &format!("{folder}/{stem}{PLACEMENTS}"))?);
                    lists.archives.extend(effective_path(source, &format!("{folder}/{stem}img"))?);
                }
                _ => {}
            }
        }
        return Ok(lists);
    }

    /// Without the archives that have nothing but models and textures. The one that goes on
    /// with a list of what stands where has the same name.
    pub(super) fn with_placements_only(mut self) -> Self
    {
        let stems: Vec<String> = self.placements.iter().map(|path| return stem(path).to_string()).collect();
        self.archives.retain(|path| return stems.iter().any(|list| return list == stem(path)));
        return self;
    }

    pub(super) fn all_but_archives(self) -> Vec<String>
    {
        let mut all = self.models;
        all.extend(self.placements);
        all.extend(self.water);
        return all;
    }
}

/// The name of a file without its folder and its ending.
fn stem(path: &str) -> &str
{
    let name = path.rsplit('/').next().unwrap_or(path);
    return name.rsplit_once('.').map_or(name, |(stem, _)| return stem);
}

fn there<S: FileSource>(source: &S, path: &str) -> Result<String, CodecError>
{
    return effective_path(source, path)?.ok_or_else(|| return CodecError::new(format!("`{path}` is missing")));
}

pub(in crate::gta_iv) fn text_of<S: FileSource>(source: &S, path: &str) -> Result<String, CodecError>
{
    return Ok(String::from_utf8_lossy(&bytes_of(source, path)?).into_owned());
}

pub(super) fn bytes_of<S: FileSource>(source: &S, path: &str) -> Result<Vec<u8>, CodecError>
{
    let length = source.file_len(path)?.ok_or_else(|| return CodecError::new(format!("`{path}` is missing")))?;
    let length = usize::try_from(length).map_err(|_| return CodecError::new(format!("`{path}` is too large")))?;
    return Ok(source.read_range(path, 0, length)?);
}

/// A path as the game writes it, from the game's folder: `platform:/DATA/MAPS/…` is in `pc`.
fn in_the_folder(path: &str) -> Option<String>
{
    let lower = path.to_ascii_lowercase();
    let (place, rest) = lower.split_once(":/")?;
    let folder = match place
    {
        "platform" | "platformimg" => "pc",
        "common" | "commonimg" => "common",
        _ => return None,
    };
    return Some(format!("{folder}/{rest}"));
}

/// What the lists say of a model.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Listed
{
    pub(super) name: String,
    /// The file with its textures.
    pub(super) textures: String,
    /// The file it is in, where that has several.
    pub(super) models: Option<String>,
    /// How far away the game still shows it, in metres.
    pub(super) seen_from: f32,
    pub(super) middle: [f32; 3],
    pub(super) reach: f32,
    /// Some things are only there at night, as lit windows are.
    pub(super) is_seen_by_day: bool,
}

/// Every model by the hash of its name.
#[derive(Default)]
pub(super) struct Models
{
    listed: HashMap<u32, Listed>,
    parents: HashMap<String, String>,
}

impl Models
{
    pub(super) fn read<S: FileSource>(source: &S, paths: &[String]) -> Result<Self, CodecError>
    {
        let mut models = Self::default();
        for path in paths
        {
            models.add(&text_of(source, path)?);
        }
        return Ok(models);
    }

    fn add(&mut self, text: &str)
    {
        let mut section = String::new();
        for line in text.lines().map(str::trim).filter(|line| return !line.is_empty() && !line.starts_with('#'))
        {
            if !line.contains(',')
            {
                section = line.to_ascii_lowercase();
                continue;
            }
            let parts: Vec<&str> = line.split(',').map(str::trim).collect();
            match (section.as_str(), parts.as_slice())
            {
                (PARENTS, [child, parent, ..]) => drop(self.parents.insert(child.to_ascii_lowercase(), parent.to_ascii_lowercase())),
                (THINGS | TIMED | MOVING | TIMED_MOVING, _) => self.listed.extend(listed(&section, &parts).map(|listed| return (label_hash(&listed.name), listed))),
                _ => {}
            }
        }
    }

    pub(super) fn of(&self, model: u32) -> Option<&Listed>
    {
        return self.listed.get(&model);
    }

    /// A file of textures and all that it has more of them in.
    pub(super) fn texture_files<'a>(&'a self, first: &'a str) -> Vec<&'a str>
    {
        let mut files = vec![first];
        while let Some(parent) = files.last().and_then(|last| return self.parents.get(*last)).filter(|parent| return !files.contains(&parent.as_str()))
        {
            files.push(parent);
        }
        return files;
    }
}

/// A line: name, textures, for moving things their movement, the distance, two numbers, the
/// least and the greatest corner, the middle and the reach of the ball around it, the file
/// with several models, and for timed things their hours.
fn listed(section: &str, parts: &[&str]) -> Option<Listed>
{
    let is_moving = [MOVING, TIMED_MOVING].contains(&section);
    let is_timed = [TIMED, TIMED_MOVING].contains(&section);
    let [name, textures, rest @ ..] = parts else
    {
        return None;
    };
    let rest = rest.get(usize::from(is_moving)..)?;
    let number = |place: usize| return rest.get(place)?.parse::<f32>().ok().filter(|number| return number.is_finite());
    let hours = if is_timed { rest.get(14)?.parse::<u32>().ok()? } else { NOON };
    return Some(Listed {
        name: name.to_ascii_lowercase(),
        textures: textures.to_ascii_lowercase(),
        models: rest.get(13).filter(|file| return !file.eq_ignore_ascii_case("null")).map(|file| return file.to_ascii_lowercase()),
        seen_from: number(0)?,
        middle: [number(9)?, number(10)?, number(11)?],
        reach: number(12)?,
        is_seen_by_day: hours & NOON != 0,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    const BALL: &str = "-1, -2, -3, 1, 2, 3, 0.5, 0.25, 0.125, 9";

    #[test]
    fn a_model_is_read_with_its_ball_its_file_and_its_hours()
    {
        let mut models = Models::default();
        models.add(&format!(
            "objs\r\n# a note\r\nHouse_01, Walls, 300, 8192, 0, {BALL}, null\r\nend\r\n\
             tobj\r\nLitWindows, Walls, 100, 0, 0, {BALL}, null, 33423487\r\nLOD_Mill, Mills, 700, 0, 0, {BALL}, Mill_LODs, 16777215\r\nend\r\n\
             anim\r\nMill, Mills, turning, 200, 0, 0, {BALL}, null\r\nend\r\ntxdp\r\nwalls, bricks\r\nBricks, Stones\r\nstones, walls\r\nend"
        ));
        let of = |name: &str| return models.of(label_hash(name)).expect("it is listed");
        let house = of("house_01");
        assert_eq!((house.seen_from, house.middle, house.reach, house.models.as_deref()), (300.0, [0.5, 0.25, 0.125], 9.0, None));
        assert!(house.is_seen_by_day && !of("litwindows").is_seen_by_day && of("lod_mill").is_seen_by_day);
        assert_eq!((of("lod_mill").models.as_deref(), of("mill").seen_from), (Some("mill_lods"), 200.0));
        assert_eq!(models.texture_files(&house.textures), ["walls", "bricks", "stones"], "a ring of them ends");
        assert_eq!(in_the_folder("platformIMG:/data/maps/Jersey/nj_05").as_deref(), Some("pc/data/maps/jersey/nj_05"));
        assert_eq!(in_the_folder("extra:/data"), None);
    }
}
