//! A file in parts, and parts as one file again.

use super::cannot;
use crate::prelude::{AppError, Path, PathBuf, fs};
use std::io::{Read, Write};

/// More parts than this are a wrong size, and nobody wants to find them in a folder.
const MOST_PARTS: u64 = 9999;

fn new_file(path: &Path) -> Result<fs::File, AppError>
{
    return fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|err| return cannot("create", path, &err));
}

/// The name of a part: `gta3.img.001`.
fn part_name(path: &Path, number: u64) -> String
{
    return format!("{}.{number:03}", path.file_name().unwrap_or_default().to_string_lossy());
}

/// Cut a file into parts of `size` bytes, in a folder. The file stays, and no other is replaced.
pub fn split_file(path: &Path, size: u64, folder: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let mut source = fs::File::open(path).map_err(|err| return cannot("read", path, &err))?;
    let length = source.metadata().map_err(|err| return cannot("read", path, &err))?.len();
    let count = if size == 0 { 0 } else { length.div_ceil(size) };
    if count < 2 || count > MOST_PARTS
    {
        return Err(AppError::Usage(format!("parts of {size} bytes make {count} of the {length} bytes of {}; 2 to {MOST_PARTS} are possible", path.display())));
    }
    let parts: Vec<PathBuf> = (1..=count).map(|number| return folder.join(part_name(path, number))).collect();
    if let Some(there) = parts.iter().find(|part| return part.exists())
    {
        return Err(AppError::Usage(format!("{} is there already; choose another folder", there.display())));
    }
    fs::create_dir_all(folder).map_err(|err| return cannot("create", folder, &err))?;
    for part in &parts
    {
        let mut into = new_file(part)?;
        std::io::copy(&mut Read::by_ref(&mut source).take(size), &mut into).map_err(|err| return cannot("write", part, &err))?;
    }
    return Ok(parts);
}

/// The parts that follow the first one: `x.001` is followed by `x.002`, as far as they are there.
pub fn parts_after(first: &Path) -> Vec<PathBuf>
{
    let name = first.to_string_lossy();
    let Some((stem, digits)) = name.rsplit_once('.').filter(|(_, digits)| return !digits.is_empty() && digits.bytes().all(|digit| return digit.is_ascii_digit())) else
    {
        return vec![first.to_path_buf()];
    };
    let begin = digits.parse::<u64>().unwrap_or(1);
    let part = |number: u64| return PathBuf::from(format!("{stem}.{number:0width$}", width = digits.len()));
    return std::iter::once(first.to_path_buf()).chain((begin.saturating_add(1)..).map(part).take_while(|part| return part.is_file())).collect();
}

/// Put files behind each other into a new one. Returns how long it is.
pub fn join_files(parts: &[PathBuf], into: &Path) -> Result<u64, AppError>
{
    // Every part is opened before the new file is made, so that a missing one leaves nothing behind.
    let mut sources = Vec::with_capacity(parts.len());
    for part in parts
    {
        sources.push((part, fs::File::open(part).map_err(|err| return cannot("read", part, &err))?));
    }
    let mut whole = new_file(into)?;
    let mut length = 0_u64;
    for (part, mut source) in sources
    {
        length = length.saturating_add(std::io::copy(&mut source, &mut whole).map_err(|err| return cannot("read", part, &err))?);
    }
    whole.flush().and_then(|()| return whole.sync_all()).map_err(|err| return cannot("write", into, &err))?;
    return Ok(length);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;

    #[test]
    fn a_file_is_the_same_after_it_was_cut_and_joined()
    {
        let root = test_fixture_root("file-parts");
        let path = root.join("big.img");
        let bytes: Vec<u8> = (0..=255).cycle().take(1000).collect();
        fs::write(&path, &bytes).expect("a file");
        let folder = root.join("parts");
        let parts = split_file(&path, 300, &folder).expect("cut");
        assert_eq!(parts.iter().map(|part| return fs::metadata(part).expect("a part").len()).collect::<Vec<_>>(), [300, 300, 300, 100]);
        assert_eq!(parts[0], folder.join("big.img.001"));
        assert_eq!(parts_after(&parts[0]), parts);
        assert_eq!(parts_after(&parts[2]), parts[2..]);
        assert_eq!(parts_after(&path), std::slice::from_ref(&path));
        let whole = root.join("whole.img");
        assert_eq!(join_files(&parts, &whole).expect("joined"), 1000);
        assert_eq!(fs::read(&whole).expect("the file"), bytes);

        assert!(split_file(&path, 300, &folder).expect_err("they are there").to_string().contains("there already"));
        assert!(join_files(&parts, &whole).is_err(), "no file is replaced");
        for size in [0, 1000, 5000]
        {
            assert!(split_file(&path, size, &root.join("other")).expect_err("one part is none").to_string().contains("2 to"));
        }
        let lost = root.join("lost.img");
        assert!(join_files(&[parts[0].clone(), root.join("gone.002")], &lost).is_err() && !lost.exists());
    }
}
