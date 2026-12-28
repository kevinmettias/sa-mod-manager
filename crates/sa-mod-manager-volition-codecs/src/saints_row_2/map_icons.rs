//! The marks of the game's own map, such as `map_store_gun`. The game keeps them
//! on a few large sheets, with the other pictures of its menus; a table says
//! where on which sheet each picture is.

use std::borrow::Cow;

use crate::MapImage;
use crate::prelude::AppError;

use super::start_places::element;
use super::texture_pack::packed_textures;

/// The table, the header of the sheets and the pixels of the sheets.
pub const ICON_FILES: [&str; 3] =
    ["bitmap_sheets.xtbl", "interface-backend.peg_pc", "interface-backend.g_peg_pc"];
/// What the name of each mark begins with.
const ICON_PREFIX: &str = "map_";

/// One mark, by the game's name for it in lower case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapIcon
{
    pub name: String,
    pub picture: MapImage,
}

/// Where on a sheet a picture is, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place
{
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

/// The pictures of these names in the bytes of [`ICON_FILES`], or without names
/// all marks of the map. One that the table puts outside of its sheet is left
/// out.
///
/// # Errors
///
/// When a file is not what its name says or a sheet cannot be read.
pub fn map_icons([table, header, pixels]: &[Vec<u8>; 3], names: Option<&[String]>) -> Result<Vec<MapIcon>, AppError>
{
    let [table_name, header_name, _] = ICON_FILES;
    let sheets = packed_textures(header, pixels)
        .ok_or_else(|| return AppError::Usage(format!("`{header_name}` is no list of textures")))?;
    let table = String::from_utf8_lossy(table);
    let mut icons: Vec<MapIcon> = Vec::new();
    for (sheet_name, mut places) in places(&table)
    {
        places.retain(|(name, _)| {
            let is_wanted = names.map_or_else(|| return name.starts_with(ICON_PREFIX), |names| return names.contains(name));
            return is_wanted && !icons.iter().any(|icon| return icon.name == *name);
        });
        let sheet = sheets.iter().find(|sheet| return sheet.name.eq_ignore_ascii_case(&sheet_name));
        let Some(sheet) = sheet.filter(|_| return !places.is_empty()) else
        {
            continue;
        };
        let sheet = sheet.picture()?;
        icons.extend(places.into_iter().filter_map(|(name, place)| return Some(MapIcon { name, picture: cut(&sheet, place)? })));
    }
    if icons.is_empty() && names.is_none()
    {
        return Err(AppError::Usage(format!("`{table_name}` has no picture whose name begins with `{ICON_PREFIX}`")));
    }
    return Ok(icons);
}

/// The name of each sheet with the pictures on it.
fn places<'table>(table: &'table Cow<'_, str>) -> impl Iterator<Item = (String, Vec<(String, Place)>)> + 'table
{
    return table.split("<BitmapSheets>").skip(1).filter_map(|sheet| {
        let pictures = sheet.split("<Properties>").skip(1).filter_map(|picture| {
            let number = |tag: &str| return element(picture, tag)?.parse::<usize>().ok();
            let place = Place {
                left: number("StartX")?,
                top: number("StartY")?,
                width: number("ImageWidth")?,
                height: number("ImageHeight")?,
            };
            return Some((element(picture, "Name")?.to_ascii_lowercase(), place));
        });
        return Some((element(sheet, "Name")?, pictures.collect()));
    });
}

/// A part of a sheet as a picture of its own.
fn cut(sheet: &MapImage, place: Place) -> Option<MapImage>
{
    const PIXEL_BYTES: usize = 4;
    let row_bytes = usize::try_from(sheet.width).ok()?.checked_mul(PIXEL_BYTES).filter(|bytes| return *bytes > 0)?;
    let from = place.left.checked_mul(PIXEL_BYTES)?;
    let to = place.width.checked_mul(PIXEL_BYTES)?.checked_add(from)?;
    let rows = sheet.rgba.chunks_exact(row_bytes).skip(place.top).take(place.height);
    let rows = rows.map(|row| return row.get(from..to)).collect::<Option<Vec<_>>>()?;
    if place.width == 0 || place.height == 0 || rows.len() != place.height
    {
        return None;
    }
    return Some(MapImage {
        width: u32::try_from(place.width).ok()?,
        height: u32::try_from(place.height).ok()?,
        rgba: rows.concat(),
    });
}

#[cfg(test)]
mod tests;
