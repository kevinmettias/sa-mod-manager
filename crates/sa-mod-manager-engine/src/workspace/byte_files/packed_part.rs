//! A packed part of a file, opened as a file of its own and put back into its place.

use super::{ByteFile, cannot, kept_files_folder};
use crate::prelude::{AppError, Path, PathBuf, fs, write_bytes_atomic};
use sa_mod_manager_byte_editing::checksum_rule::ChecksumRule;
use sa_mod_manager_byte_editing::inner_files::{InnerFile, InnerSearch, LengthField, LengthOf, inner_files, repack, take_out};
use sa_mod_manager_byte_editing::source::ByteSource;

/// Where a part was unpacked from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnpackedFrom
{
    pub file: PathBuf,
    pub at: u64,
    /// How that file keeps its own checksum, when somebody found that out.
    pub rule: Option<ChecksumRule>,
}

/// The packed part that begins at `at`.
pub fn packed_part_at(file: &ByteFile, at: u64) -> Result<InnerFile, AppError>
{
    let search = InnerSearch { range: at..file.document.end(), goes_inside: true, limit: 1 };
    let found = inner_files(&file.document, &search, &|_| return true).into_iter().next();
    return found.filter(|part| return part.at == at && part.packed.is_some()).ok_or_else(|| {
        return AppError::Usage(format!("no packed part of {} begins at {at:#x}; `hex files` lists them", file.path().display()));
    });
}

/// Unpack a part of a file into a file of its own, in a folder of the manager. Returns that file, and what it has to
/// be put back with.
pub fn unpack_part(file: &ByteFile, part: &InnerFile) -> Result<(PathBuf, UnpackedFrom), AppError>
{
    let folder = kept_files_folder(file.path()).join("unpacked");
    let stem = file.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let path = folder.join(format!("{stem}-{:08X}.{}", part.at, part.content()));
    let mut content = Vec::new();
    take_out(&file.document, part, true, &mut content).map_err(AppError::Usage)?;
    fs::create_dir_all(&folder).map_err(|err| return cannot("create", &folder, &err))?;
    write_bytes_atomic(&path, &content)?;
    return Ok((path, UnpackedFrom { file: file.path().to_path_buf(), at: part.at, rule: file.checksum_rule().copied() }));
}

/// Give a packed part another content, and correct the lengths that the file has of it. Nothing is written yet.
pub fn repack_part(file: &mut ByteFile, at: u64, content: &[u8]) -> Result<Vec<LengthField>, AppError>
{
    let part = packed_part_at(file, at)?;
    let repacked = repack(&file.document, &part, content).map_err(AppError::Usage)?;
    file.document.replace_all("Packed again", &repacked.changes).map_err(AppError::Usage)?;
    return Ok(repacked.lengths);
}

/// The lengths that were corrected, for a person.
#[must_use]
pub fn told_lengths(lengths: &[LengthField]) -> String
{
    if lengths.is_empty()
    {
        return "no length of it was found in the file".to_string();
    }
    let told = lengths.iter().map(|field| {
        let of = match field.of
        {
            LengthOf::Packed => "packed",
            LengthOf::Content => "unpacked",
            LengthOf::File => "of the file",
        };
        return format!("{:X} ({of})", field.at);
    });
    return format!("the lengths at {} were corrected", told.collect::<Vec<_>>().join(", "));
}

/// Put the content of an unpacked part back into its file and write that, with the checksum it needs. Returns what was
/// done, in words.
pub fn put_part_back(from: &UnpackedFrom, content: &[u8]) -> Result<String, AppError>
{
    let mut file = ByteFile::open(&from.file)?;
    if let Some(rule) = from.rule
    {
        file.keep_checksum(rule)?;
    }
    let lengths = repack_part(&mut file, from.at, content)?;
    if !file.document.is_changed()
    {
        return Ok(format!("{} has that content already", from.file.display()));
    }
    let checksum = if file.mend_checksum()? { ", the checksum fits" } else { "" };
    let written = file.write("a packed part was changed")?;
    return Ok(format!("packed again into {}: {}{checksum}; the file from before is {}", from.file.display(), told_lengths(&lengths), written.backup));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;

    /// A save with a checksum, the length of its packed part, and that part, which is packed without any gain.
    fn save(content: &[u8], rule: &ChecksumRule) -> Vec<u8>
    {
        let length = u16::try_from(content.len()).expect("small");
        let mut packed = vec![0x78, 0x01, 1];
        packed.extend(length.to_le_bytes());
        packed.extend((!length).to_le_bytes());
        packed.extend(content);
        let (low, high) = content.iter().fold((1_u32, 0_u32), |(low, high), byte| {
            let low = (low + u32::from(*byte)) % 65_521;
            return (low, (high + low) % 65_521);
        });
        packed.extend((high << 16 | low).to_be_bytes());
        let mut save = [&b"SAVE\0\0\0\0"[..], &u32::try_from(packed.len()).expect("small").to_le_bytes(), &packed].concat();
        let sum = rule.compute(&save).expect("computed");
        save[4..8].copy_from_slice(&sum);
        return save;
    }

    #[test]
    fn a_packed_part_is_opened_changed_and_put_back()
    {
        let root = test_fixture_root("packed-part");
        let rule = ChecksumRule::parse("crc32 0x8..end at 0x4").expect("a rule");
        let content: Vec<u8> = (0..500_u32).map(|number| return u8::try_from(number * number % 251).expect("small")).collect();
        let path = root.join("slot.sav");
        fs::write(&path, save(&content, &rule)).expect("a save");
        let mut file = ByteFile::open(&path).expect("opened");
        file.keep_checksum(rule).expect("it fits");
        let part = packed_part_at(&file, 12).expect("the packed part");
        let (unpacked, from) = unpack_part(&file, &part).expect("unpacked");
        assert_eq!(fs::read(&unpacked).expect("read"), content);
        let mut changed = content.clone();
        changed[100..104].copy_from_slice(&99_999_i32.to_le_bytes());
        let told = put_part_back(&from, &changed).expect("put back");
        assert!(told.contains("the lengths at 8 (packed) were corrected, the checksum fits"), "{told}");
        let written = ByteFile::open(&path).expect("opened again");
        assert!(rule.fits(&written.held_bytes().expect("small")));
        let part = packed_part_at(&written, 12).expect("still there");
        assert_eq!(unpack_part(&written, &part).map(|(path, _)| return fs::read(path).expect("read")).expect("unpacked"), changed);
        assert!(packed_part_at(&written, 13).expect_err("none").to_string().contains("hex files"));
    }
}
