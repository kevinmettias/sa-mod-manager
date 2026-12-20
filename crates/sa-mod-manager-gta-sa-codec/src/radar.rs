#![cfg_attr(not(test), allow(dead_code))]
//! Radar tiles read from the install's `models/gta3.img`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{CodecContext, CodecError as AppError, MapImage};

const IMG_RELATIVE: [&str; 2] = ["models", "gta3.img"];
const VER2_MAGIC: &[u8; 4] = b"VER2";
const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 32;
const NAME_BYTES: usize = 24;
const SECTOR_BYTES: usize = 2048;

fn img_path(install_root: &Path) -> PathBuf
{
    let mut path = install_root.to_path_buf();
    for part in IMG_RELATIVE
    {
        path = path.join(part);
    }
    return path;
}

pub(super) fn source_identity(
    install_root: &Path,
    grid: Option<[usize; 2]>,
) -> Result<Option<String>, AppError>
{
    let path = img_path(install_root);
    if !path.is_file()
    {
        return Ok(None);
    }
    let hash = sa_mod_manager_content_identity::sha256_file(&path)
        .with_context(|| format!("hash radar archive {}", path.display()))?;
    let grid_text = match grid
    {
        Some([columns, rows]) => format!(":{columns}x{rows}"),
        None => String::new(),
    };
    return Ok(Some(format!("{hash}{grid_text}")));
}

pub(super) fn radar_image(
    install_root: &Path,
    grid: Option<[usize; 2]>,
) -> Result<Option<MapImage>, AppError>
{
    let path = img_path(install_root);
    if !path.is_file()
    {
        return Ok(None);
    }
    let entries = read_entries(&path)?;
    let radar_entries: Vec<ImgEntry> = entries
        .into_iter()
        .filter(|entry| entry.name.to_ascii_lowercase().contains("radar"))
        .collect();
    if radar_entries.is_empty()
    {
        return Ok(None);
    }
    let expected = grid.map(|[columns, rows]| columns.saturating_mul(rows));
    if let Some(expected) = expected
    {
        if radar_entries.len() < expected
        {
            return Ok(None);
        }
    }
    let mut tiles = Vec::new();
    for entry in &radar_entries
    {
        let data = read_entry_bytes(&path, entry)?;
        let Ok(image) = image::load_from_memory(&data) else
        {
            return Ok(None);
        };
        tiles.push(image.to_rgba8());
    }
    if let Some([columns, rows]) = grid
    {
        if let Some(stitched) = stitch_tiles(&tiles, columns, rows)
        {
            let (width, height) = stitched.dimensions();
            return Ok(Some(MapImage {
                width,
                height,
                rgba: stitched.into_raw(),
            }));
        }
        return Ok(None);
    }
    let Some(first) = tiles.first() else
    {
        return Ok(None);
    };
    let (width, height) = first.dimensions();
    return Ok(Some(MapImage {
        width,
        height,
        rgba: first.clone().into_raw(),
    }));
}

struct ImgEntry
{
    name: String,
    offset_sectors: u32,
    archive_sectors: u16,
}

fn read_entries(path: &Path) -> Result<Vec<ImgEntry>, AppError>
{
    let mut buffer = Vec::new();
    let mut file = fs::File::open(path)
        .with_context(|| format!("open radar archive {}", path.display()))?;
    let mut header = [0u8; HEADER_BYTES];
    use std::io::Read;
    file.read_exact(&mut header)
        .with_context(|| format!("read header {}", path.display()))?;
    if &header[..4] != VER2_MAGIC
    {
        return Ok(Vec::new());
    }
    let count = u32::from_le_bytes([
        header[4], header[5], header[6], header[7],
    ]);
    let directory_bytes = usize::try_from(count)
        .unwrap_or(0)
        .saturating_mul(ENTRY_BYTES);
    if directory_bytes > 64 * 1024 * 1024
    {
        return Ok(Vec::new());
    }
    buffer.resize(directory_bytes, 0);
    file.read_exact(&mut buffer)
        .with_context(|| format!("read directory {}", path.display()))?;
    let mut entries = Vec::new();
    for record in buffer.chunks_exact(ENTRY_BYTES)
    {
        let name_bytes = record.get(..NAME_BYTES).unwrap_or(&[]);
        let end = name_bytes.iter().position(|byte| *byte == 0).unwrap_or(name_bytes.len());
        let name = String::from_utf8_lossy(name_bytes.get(..end).unwrap_or(&[])).into_owned();
        let offset_sectors = record
            .get(NAME_BYTES..ENTRY_BYTES)
            .and_then(|rest| rest.get(..4))
            .and_then(|bytes| bytes.try_into().ok())
            .map(u32::from_le_bytes)
            .unwrap_or(0);
        let archive_sectors = record
            .get(28..30)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u16::from_le_bytes)
            .unwrap_or(0);
        entries.push(ImgEntry {
            name,
            offset_sectors,
            archive_sectors,
        });
    }
    return Ok(entries);
}

fn read_entry_bytes(path: &Path, entry: &ImgEntry) -> Result<Vec<u8>, AppError>
{
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(path)
        .with_context(|| format!("open radar archive {}", path.display()))?;
    let offset = u64::from(entry.offset_sectors).saturating_mul(SECTOR_BYTES as u64);
    let length = usize::from(entry.archive_sectors).saturating_mul(SECTOR_BYTES);
    file.seek(SeekFrom::Start(offset))
        .with_context(|| format!("seek entry {} in {}", entry.name, path.display()))?;
    let mut data = vec![0u8; length];
    file.read_exact(&mut data)
        .with_context(|| format!("read entry {} from {}", entry.name, path.display()))?;
    return Ok(data);
}

fn stitch_tiles(tiles: &[image::RgbaImage], columns: usize, rows: usize) -> Option<image::RgbaImage>
{
    if columns == 0 || rows == 0 || tiles.len() < columns.saturating_mul(rows)
    {
        return None;
    }
    let first = tiles.first()?;
    let (tile_width, tile_height) = first.dimensions();
    let width = u32::try_from(columns).ok()?.checked_mul(tile_width)?;
    let height = u32::try_from(rows).ok()?.checked_mul(tile_height)?;
    let mut stitched = image::RgbaImage::new(width, height);
    for row in 0..rows
    {
        for column in 0..columns
        {
            let tile = tiles.get(row.saturating_mul(columns).saturating_add(column))?;
            let x = u32::try_from(column).ok()?.checked_mul(tile_width)?;
            let y = u32::try_from(row).ok()?.checked_mul(tile_height)?;
            image::imageops::overlay(&mut stitched, tile, i64::from(x), i64::from(y));
        }
    }
    return Some(stitched);
}
