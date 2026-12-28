//! Reading the files of the Steam client, each up to a size that none of them
//! has. What goes wrong is told by the name of the file: the folder it lies in
//! can hold the number of an account.

use sa_mod_manager_foundation::app_error::AppError;
use std::fs;
use std::path::Path;

const LARGEST: u64 = 64 * 1024 * 1024;

/// The bytes of a file, or nothing when there is no such file.
pub(crate) fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>, AppError>
{
    let name = path.file_name().map_or_else(String::new, |name| return name.to_string_lossy().into_owned());
    let Ok(about) = fs::metadata(path) else
    {
        return Ok(None);
    };
    if about.len() > LARGEST
    {
        return Err(AppError::Usage(format!("{name} has {} bytes, too many for a file of Steam's", about.len())));
    }
    return fs::read(path).map(Some).map_err(|error| return AppError::Usage(format!("{name} cannot be read: {error}")));
}

/// The text of a file. Steam writes UTF-8; a byte that is none is replaced.
pub(crate) fn read_text(path: &Path) -> Result<Option<String>, AppError>
{
    let bytes = read_bytes(path)?;
    return Ok(bytes.map(|bytes| return String::from_utf8_lossy(&bytes).into_owned()));
}
