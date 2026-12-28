//! The `map_icons` response: the marks a game puts on its own map, each a small
//! picture with the name the game gives its texture.
//!
//! The pixels are handed over as those of `map_image` are: every icon says where
//! they lie in the module's memory.

use crate::codec::MapImage;
use crate::limits::{MAX_ICON_SIDE, MAX_ICONS, MAX_ICONS_BYTES, megabytes};
use crate::map_image::{MapImagePayload, picture_of};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct MapIconsResponse
{
    #[serde(default)]
    icons: Option<Vec<MapIconPayload>>,
}

#[derive(Deserialize)]
struct MapIconPayload
{
    name: String,
    #[serde(flatten)]
    picture: MapImagePayload,
}

/// Decode a `map_icons` response. Of a module that was asked for `asked`, what
/// it gives beyond them is dropped. `memory` is the module's linear memory, or
/// `None` when the answer did not come from a sandboxed module.
pub(crate) fn decode_response(
    text: &str,
    asked: Option<&[&str]>,
    memory: Option<&[u8]>,
) -> Result<Option<BTreeMap<String, MapImage>>, String>
{
    let response: MapIconsResponse = serde_json::from_str(text).map_err(|err| return err.to_string())?;
    let Some(given) = response.icons else
    {
        return Ok(None);
    };
    if given.is_empty() && asked.is_none()
    {
        return Err("the codec found no icons and gave no reason".to_string());
    }
    if given.len() > MAX_ICONS
    {
        return Err(format!("{} icons are more than the {MAX_ICONS} an answer may have", given.len()));
    }
    let mut icons = BTreeMap::new();
    let mut bytes = 0_usize;
    for MapIconPayload { name, picture } in given
    {
        if name.trim().is_empty() || name.chars().any(char::is_uppercase)
        {
            return Err(format!("`{name}` is no name of an icon; it is in lower case"));
        }
        if asked.is_some_and(|asked| return !asked.contains(&name.as_str()))
        {
            continue;
        }
        let (width, height) = (picture.width, picture.height);
        if width == 0 || height == 0 || width > MAX_ICON_SIDE || height > MAX_ICON_SIDE
        {
            return Err(format!("the icon `{name}` is {width}x{height}; a side has 1 to {MAX_ICON_SIDE} pixels"));
        }
        let picture = picture_of(picture, memory).map_err(|reason| return format!("the icon `{name}`: {reason}"))?;
        bytes = bytes.saturating_add(picture.rgba.len());
        if bytes > MAX_ICONS_BYTES
        {
            return Err(format!("the icons take more than {} MB", megabytes(MAX_ICONS_BYTES)));
        }
        if icons.contains_key(&name)
        {
            return Err(format!("the icon `{name}` is there twice"));
        }
        icons.insert(name, picture);
    }
    return Ok(Some(icons));
}

#[cfg(test)]
mod tests;
