//! The marks of the game's own map: the `radar_*` textures of `models/hud.txd`,
//! such as `radar_spray` for a spray shop and `radar_centre` for the player. A
//! mod that draws them anew replaces this file.

use crate::texture_dictionary::textures;
use crate::{CodecError, MapImage};

/// The file that holds them.
pub const ICON_FILE: &str = "models/hud.txd";
/// What the name of each of them begins with.
const ICON_PREFIX: &str = "radar_";

/// One mark, by the game's name for it in lower case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapIcon
{
    pub name: String,
    pub picture: MapImage,
}

/// The marks in the bytes of [`ICON_FILE`]: those of `names`, or all of them.
pub fn map_icons(bytes: &[u8], names: Option<&[String]>) -> Result<Vec<MapIcon>, CodecError>
{
    let textures = textures(bytes).ok_or_else(|| return CodecError::new(format!("`{ICON_FILE}` is no texture dictionary of the game")))?;
    let mut icons: Vec<MapIcon> = Vec::new();
    for texture in &textures
    {
        let name = texture.name.to_ascii_lowercase();
        let is_wanted = names.map_or_else(|| return name.starts_with(ICON_PREFIX), |names| return names.contains(&name));
        if is_wanted && !icons.iter().any(|icon| return icon.name == name)
        {
            icons.push(MapIcon { name, picture: texture.picture()? });
        }
    }
    if icons.is_empty() && names.is_none()
    {
        return Err(CodecError::new(format!("`{ICON_FILE}` has no texture whose name begins with `{ICON_PREFIX}`")));
    }
    return Ok(icons);
}

#[cfg(test)]
mod tests;
