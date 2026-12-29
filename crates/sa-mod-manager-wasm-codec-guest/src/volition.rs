//! The game folder as the Volition format readers see it, and the answers the
//! Saints Row packages share.

use crate::GameFolder;
use crate::answers::image_response;
use crate::failure::refuse;
use crate::host_files::{contained_directory_entries, contained_file_size, read_lz4, read_range_exact, read_unpacked};
use sa_mod_manager_volition_codecs::volition_texture::{
    GekvFormat, decode_gekv_pixels, read_gekv_header,
};
use serde_json::Value;

const MAX_EFFECTIVE_FILE_BYTES: i64 = 32 * 1024 * 1024;

impl sa_mod_manager_volition_codecs::saints_row_2::FileSource for GameFolder
{
    fn read_loose(&self, file_name: &str) -> Option<Result<Vec<u8>, String>>
    {
        let loose = format!("Mods/{file_name}");
        let size = contained_file_size(&loose)?;
        if size > u64::try_from(MAX_EFFECTIVE_FILE_BYTES).unwrap_or(0)
        {
            return Some(Err("loose file exceeds maximum effective file size".to_string()));
        }
        let size = usize::try_from(size)
            .map_err(|_| "loose file size too large".to_string());
        return Some(size.and_then(|size| {
            read_range_exact(&loose, 0, size)
                .ok_or_else(|| format!("read loose file `{loose}` failed"))
        }));
    }

    fn list_root_archives(&self) -> Result<Vec<String>, String>
    {
        let Some(entries) = contained_directory_entries(".") else
        {
            return Ok(Vec::new());
        };
        let mut archives = Vec::new();
        for (name, is_dir) in entries
        {
            if is_dir || !name.to_ascii_lowercase().ends_with(".vpp_pc")
            {
                continue;
            }
            archives.push(name);
        }
        return Ok(archives);
    }

    fn archive_len(&self, archive: &str) -> Result<Option<u64>, String>
    {
        return Ok(contained_file_size(archive));
    }

    fn read_archive_range(
        &self,
        archive: &str,
        offset: u64,
        length: u64,
    ) -> Result<Vec<u8>, String>
    {
        let length = usize::try_from(length)
            .map_err(|_| "archive range length too large".to_string())?;
        return read_range_exact(archive, offset, length)
            .ok_or_else(|| format!("read archive range {offset}+{length} from `{archive}` failed"));
    }

    fn read_zlib(&self, archive: &str, (offset, length): (u64, u64), unpacked: usize) -> Result<Vec<u8>, String>
    {
        return read_unpacked(archive, offset, length, unpacked).ok_or_else(|| return format!("unpack {length} bytes at {offset} of `{archive}` failed"));
    }

    fn read_lz4(&self, archive: &str, place: (u64, u64), skip: u64, unpacked: usize) -> Result<Vec<u8>, String>
    {
        return read_lz4(archive, place, skip, unpacked).ok_or_else(|| return format!("unpack {} bytes at {} of `{archive}` failed", place.1, place.0));
    }
}

/// The effective copy of a game file: loose in `Mods`, else from the archives.
pub fn read_effective_file(file_name: &str) -> Vec<u8>
{
    let result = sa_mod_manager_volition_codecs::saints_row_2::read_effective_file_from(
        &GameFolder,
        file_name,
    );
    return match result
    {
        Ok(Some(bytes)) => bytes,
        Ok(None) => refuse(format!(
            "`{file_name}` is not in Mods or in a .vpp_pc archive of the game folder"
        )),
        Err(reason) => refuse(reason),
    };
}

/// Decode a GEKV texture given as its header file and its pixel file.
pub fn gekv_response(label: &str, format: &GekvFormat, header: &[u8], pixels: &[u8]) -> Value
{
    let texture = read_gekv_header(header, label, format).unwrap_or_else(|reason| refuse(reason));
    let image = decode_gekv_pixels(pixels, &texture)
        .unwrap_or_else(|reason| refuse(format!("texture `{label}`: {reason}")));
    return image_response(image.width, image.height, image.rgba);
}
