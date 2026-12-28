//! The marks of the game's own map, with the letters of the contacts among them:
//! the textures of `blips.wtd`. Each episode has a file of its own, whose marks
//! have the name of its folder before theirs, such as `tlad/episode_blip_7`: the
//! episodes give the same names to other pictures.

use crate::image_archive::EntryRange;
use crate::resource::ResourceReader;
use crate::texture_dictionary::read_textures;
use crate::texture_pixels::read_picture;
use crate::{CodecError, FileSource, MapImage};

use super::effective_path;

/// What the names of a file's marks begin with, and the file.
const DICTIONARIES: [(&str, &str); 3] = [
    ("", "pc/textures/blips.wtd"),
    ("tlad/", "TLAD/pc/textures/blips.wtd"),
    ("tbogt/", "TBoGT/pc/textures/blips.wtd"),
];

/// One mark, by the game's name for it in lower case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapIcon
{
    pub name: String,
    pub picture: MapImage,
}

/// The files of an install that hold the marks, of the game and of the episodes
/// it has.
pub fn icon_sources<S: FileSource>(source: &S) -> Result<Vec<String>, CodecError>
{
    return Ok(sources(source)?.into_iter().map(|(_, path)| return path).collect());
}

fn sources<S: FileSource>(source: &S) -> Result<Vec<(&'static str, String)>, CodecError>
{
    let mut found = Vec::new();
    for (prefix, path) in DICTIONARIES
    {
        found.extend(effective_path(source, path)?.map(|path| return (prefix, path)));
    }
    if found.is_empty()
    {
        let [(_, base), ..] = DICTIONARIES;
        return Err(CodecError::new(format!("`{base}` is missing")));
    }
    return Ok(found);
}

/// The marks of an install: those of `names`, or all of them.
pub fn map_icons<S: FileSource>(source: &S, names: Option<&[String]>) -> Result<Vec<MapIcon>, CodecError>
{
    let mut icons = Vec::new();
    for (prefix, path) in sources(source)?
    {
        let own = |name: &str| return name.strip_prefix(prefix).filter(|own| return !own.contains('/')).map(str::to_string);
        let wanted: Option<Vec<String>> = names.map(|names| return names.iter().filter_map(|name| return own(name)).collect());
        if wanted.as_ref().is_some_and(Vec::is_empty)
        {
            continue;
        }
        let found = read_icons(source, &path, wanted.as_deref()).map_err(|err| return err.within(&format!("read `{path}`")))?;
        icons.extend(found.into_iter().map(|icon| return MapIcon { name: format!("{prefix}{}", icon.name), ..icon }));
    }
    return Ok(icons);
}

fn read_icons<S: FileSource>(source: &S, path: &str, names: Option<&[String]>) -> Result<Vec<MapIcon>, CodecError>
{
    let length = source.file_len(path)?.unwrap_or(0);
    let mut reader = ResourceReader::open(source, path, EntryRange { offset: 0, length })?;
    let mut textures = read_textures(&mut reader)?;
    // The resource is unpacked from the front, once.
    textures.sort_by_key(|texture| return texture.data_offset);
    let mut icons: Vec<MapIcon> = Vec::new();
    for texture in textures
    {
        let is_wanted = names.is_none_or(|names| return names.contains(&texture.name));
        if is_wanted && !icons.iter().any(|icon| return icon.name == texture.name)
        {
            let picture = read_picture(&mut reader, &texture)?;
            icons.push(MapIcon { name: texture.name, picture });
        }
    }
    return Ok(icons);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::indexing_slicing)]
mod tests;
