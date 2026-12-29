//! Files that stand inside of another one, taken out into a folder.

use super::cannot;
use crate::prelude::{AppError, Path, PathBuf, fs};
use sa_mod_manager_byte_editing::inner_files::{InnerFile, take_out};
use sa_mod_manager_byte_editing::source::ByteSource;
use std::io::{BufWriter, Write};

/// What the file is called that is taken out: where it came from, and what it is.
fn name_of(from: &str, file: &InnerFile, is_unpacked: bool) -> String
{
    let ending = file.packed.filter(|_| return is_unpacked).map_or(file.ending, |packed| return packed.ending);
    return format!("{from}-{:08X}.{ending}", file.at);
}

/// Write files that were found in `source` into a folder. `from` is what their names begin with, and `is_unpacked`
/// writes what is in the packed ones. No file that is there already is replaced. `goes_on` is told before each file
/// how many are done, and ends it with `false`.
pub fn take_out_files(source: &dyn ByteSource, files: &[InnerFile], from: &str, is_unpacked: bool, folder: &Path, goes_on: &dyn Fn(usize) -> bool) -> Result<Vec<PathBuf>, AppError>
{
    let paths: Vec<PathBuf> = files.iter().map(|file| return folder.join(name_of(from, file, is_unpacked))).collect();
    if let Some(there) = paths.iter().find(|path| return path.exists())
    {
        return Err(AppError::Usage(format!("{} is there already; choose another folder", there.display())));
    }
    fs::create_dir_all(folder).map_err(|err| return cannot("create", folder, &err))?;
    let mut done = Vec::with_capacity(paths.len());
    for (file, path) in files.iter().zip(paths)
    {
        if !goes_on(done.len())
        {
            break;
        }
        let new = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|err| return cannot("create", &path, &err))?;
        let mut into = BufWriter::new(new);
        take_out(source, file, is_unpacked, &mut into).map_err(|why| return AppError::Usage(format!("{}: {why}", path.display())))?;
        into.flush().map_err(|err| return cannot("write", &path, &err))?;
        done.push(path);
    }
    return Ok(done);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;
    use sa_mod_manager_byte_editing::inner_files::{InnerSearch, inner_files};

    #[test]
    fn files_are_taken_out_and_none_is_replaced()
    {
        let folder = test_fixture_root("inner-files").join("out");
        let mut whole = b"in front".to_vec();
        for size in [40u32, 60]
        {
            whole.extend([&b"RIFF"[..], &size.to_le_bytes(), b"WEBP"].concat());
            whole.resize(whole.len() + usize::try_from(size).expect("small") - 4, 7);
        }
        let files = inner_files(&whole, &InnerSearch { range: 0..u64::MAX, goes_inside: false, limit: 10 }, &|_| return true);
        let paths = take_out_files(&whole, &files, "sounds", true, &folder, &|_| return true).expect("taken out");
        let names: Vec<String> = paths.iter().map(|path| return path.file_name().expect("a name").to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["sounds-00000008.webp", "sounds-00000038.webp"]);
        assert_eq!(fs::read(&paths[1]).expect("the second"), whole[0x38..]);
        assert!(take_out_files(&whole, &files, "sounds", true, &folder, &|_| return true).expect_err("refused").to_string().contains("there already"));
        let other = folder.with_file_name("other");
        assert_eq!(take_out_files(&whole, &files, "sounds", true, &other, &|done| return done < 1).expect("ended").len(), 1);
    }
}
