//! Running a script of another hex editor over an opened file. It works on a copy of the bytes and gets no
//! other file. What it makes of them is one change of the document, and files that it makes go into a folder
//! that the person chooses.

use super::cannot;
use crate::prelude::{AppError, Path, PathBuf, fs};
use sa_mod_manager_byte_templates::{MadeFile, RunOptions};
use std::io::Write;
use std::ops::Range;

/// A file up to this size can be opened by a script.
const MOST_OPENED: u64 = 64 * 1024 * 1024;
/// Characters that Windows allows in no name.
const NOT_IN_A_NAME: &str = "<>:\"|?*";

/// The files that the answers name. Who answers with the name of a file lets the script open it.
fn named_files(answers: &[String]) -> Vec<MadeFile>
{
    let named = answers.iter().filter(|answer| {
        let path = Path::new(answer.as_str());
        return path.is_absolute() && fs::metadata(path).is_ok_and(|about| return about.is_file() && about.len() <= MOST_OPENED);
    });
    return named.filter_map(|answer| return Some(MadeFile { name: answer.clone(), bytes: fs::read(answer).ok()? })).collect();
}

/// What a script is told about the file, and that it may change it.
#[must_use]
pub fn script_options(script: &Path, path: &Path, selection: Range<u64>, answers: Vec<String>) -> RunOptions
{
    return RunOptions {
        may_change: true,
        file_name: path.display().to_string(),
        script_name: script.display().to_string(),
        selection,
        other_files: named_files(&answers),
        answers,
        ..RunOptions::default()
    };
}

/// The name that a file made by a script gets here. A script names a place anywhere on the computer, of
/// which only the last part counts.
#[must_use]
pub fn name_of_made(made: &MadeFile, index: usize) -> String
{
    let last = made.name.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = last.chars().filter(|character| return !character.is_control() && !NOT_IN_A_NAME.contains(*character)).collect();
    let name = name.trim().trim_end_matches('.').to_string();
    return if name.is_empty() { format!("new file {}.bin", index.saturating_add(1)) } else { name };
}

/// Write the files that a script made into a folder. None that is there already is touched.
pub fn keep_made_files(folder: &Path, made: &[MadeFile]) -> Result<Vec<PathBuf>, AppError>
{
    let paths: Vec<PathBuf> = made.iter().enumerate().map(|(index, made)| return folder.join(name_of_made(made, index))).collect();
    if let Some(there) = paths.iter().find(|path| return path.exists())
    {
        return Err(AppError::Usage(format!("{} is there already; choose another folder", there.display())));
    }
    fs::create_dir_all(folder).map_err(|err| return cannot("create", folder, &err))?;
    for (path, made) in paths.iter().zip(made)
    {
        let file = fs::OpenOptions::new().write(true).create_new(true).open(path);
        let mut file = file.map_err(|err| return cannot("create", path, &err))?;
        file.write_all(&made.bytes).map_err(|err| return cannot("write", path, &err))?;
    }
    return Ok(paths);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;

    fn made(name: &str) -> MadeFile
    {
        return MadeFile { name: name.to_string(), bytes: vec![1, 2] };
    }

    #[test]
    fn a_script_only_chooses_the_last_part_of_a_name()
    {
        for (asked, kept) in [("C:\\Windows\\one.txt", "one.txt"), ("../../two.bin", "two.bin"), ("", "new file 1.bin"), ("..", "new file 1.bin"), ("a:b?.txt", "ab.txt")]
        {
            assert_eq!(name_of_made(&made(asked), 0), kept, "{asked}");
        }
    }

    #[test]
    fn a_script_gets_the_files_that_an_answer_names_and_no_others()
    {
        let folder = test_fixture_root("opened-files");
        let named = folder.join("named.bin");
        fs::write(&named, [5]).expect("a file");
        let answers = vec!["12".to_string(), named.display().to_string(), folder.join("gone.bin").display().to_string(), folder.display().to_string()];
        let options = script_options(Path::new("x.1sc"), &folder.join("open.bin"), 0..0, answers);
        assert_eq!(options.other_files, [MadeFile { name: named.display().to_string(), bytes: vec![5] }]);
    }

    #[test]
    fn files_of_a_script_never_replace_others()
    {
        let folder = test_fixture_root("made-files").join("new");
        let paths = keep_made_files(&folder, &[made("D:\\one.txt"), made("")]).expect("written");
        assert_eq!(paths, [folder.join("one.txt"), folder.join("new file 2.bin")]);
        assert_eq!(fs::read(&paths[0]).expect("there"), [1, 2]);
        fs::write(&paths[0], b"mine").expect("changed");
        let why = keep_made_files(&folder, &[made("three.txt"), made("one.txt")]).expect_err("refused").to_string();
        assert!(why.contains("there already"), "{why}");
        assert_eq!(fs::read(&paths[0]).expect("there"), b"mine");
        assert!(!folder.join("three.txt").exists(), "nothing is written when one of them is refused");
    }
}
