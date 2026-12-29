//! Which files of the game the city is read from.

use crate::saints_row_2::FileSource;
use super::city::City;
use super::vpp::{each_nested_file, read_vpp6_entry_from};

/// Where the archives are: in the Remastered, and in the original game.
const FOLDERS: [&str; 2] = ["cache/", "packfiles/pc/cache/"];
pub(super) const CITY_ARCHIVE: &str = "sr3_city_0.vpp_pc";
/// The archive with what is there only close by: the rooms, the doors, most of the people.
pub(super) const CITY_FROM_NEAR: &str = "sr3_city_1.vpp_pc";
/// The expansions, which a game need not have.
const EXPANSION_ARCHIVES: [&str; 3] = ["dlc1.vpp_pc", "dlc2.vpp_pc", "dlc3.vpp_pc"];
pub(super) const ZONE_EXTENSION: &str = "czn_pc";
/// The English texts with the names of the hoods, and the archive they are in.
const TEXT_ARCHIVE: &str = "misc.vpp_pc";
const HOOD_TEXTS: &str = "hud_us.le_strings";
/// The part of an archive that tells whether it is the same one: its head and the
/// start of its index, which names every file with its size.
const IDENTITY_BYTES: u64 = 0x1_0000;

/// The game's own files, in the folder where this edition has them.
#[derive(Clone, Copy, Debug)]
pub struct CityFiles
{
    folder: &'static str,
}

impl CityFiles
{
    /// # Errors
    ///
    /// When the game folder has no archive of the city.
    pub fn find<S: FileSource>(source: &S) -> Result<Self, String>
    {
        for folder in FOLDERS
        {
            if source.archive_len(&format!("{folder}{CITY_ARCHIVE}"))?.is_some()
            {
                return Ok(Self { folder });
            }
        }
        return Err(format!("the game folder has no `{CITY_ARCHIVE}` in {}", FOLDERS.map(|folder| return format!("`{folder}`")).join(" or ")));
    }

    /// An archive in the folder where this edition has them.
    pub(super) fn archive(self, name: &str) -> String
    {
        return format!("{}{name}", self.folder);
    }

    fn zones(self) -> impl Iterator<Item = String>
    {
        return [CITY_ARCHIVE].into_iter().chain(EXPANSION_ARCHIVES).map(move |archive| return format!("{}{archive}", self.folder));
    }

    /// The English texts with the names of the hoods.
    ///
    /// # Errors
    ///
    /// When they are not where the game has them.
    pub fn hood_texts<S: FileSource>(self, source: &S) -> Result<Vec<u8>, String>
    {
        let archive = format!("{}{TEXT_ARCHIVE}", self.folder);
        return read_vpp6_entry_from(source, &archive, HOOD_TEXTS)?.ok_or_else(|| return format!("`{HOOD_TEXTS}` is not in `{archive}`"));
    }
}

/// The whole city and what the expansions put into it.
///
/// # Errors
///
/// When an archive of the city cannot be read.
pub fn read_city<S: FileSource>(source: &S, files: CityFiles) -> Result<City, String>
{
    let mut city = City::default();
    for archive in files.zones()
    {
        each_nested_file(source, &archive, ZONE_EXTENSION, |_| return true, |_, zone| return city.add_zone(zone))?;
    }
    return Ok(city);
}

/// What changes when one of the files does: the size and the start of each.
///
/// # Errors
///
/// When an archive cannot be read.
pub fn city_identity<S: FileSource>(source: &S, files: CityFiles) -> Result<Vec<Vec<u8>>, String>
{
    let mut parts = Vec::new();
    for archive in files.zones().chain([TEXT_ARCHIVE, CITY_FROM_NEAR].map(|name| return files.archive(name)))
    {
        let length = source.archive_len(&archive)?.unwrap_or(0);
        let start = match length
        {
            0 => Vec::new(),
            _ => source.read_archive_range(&archive, 0, length.min(IDENTITY_BYTES))?,
        };
        parts.push([length.to_le_bytes().to_vec(), start].concat());
    }
    return Ok(parts);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::*;
    use super::super::test_archives::{Keeping, archive_of, container_archive};
    use super::super::string_table::tables::string_table;
    use super::super::zone_objects::zones::{Placed, place, text, zone};

    /// A game folder with these archives.
    struct Folder(BTreeMap<String, Vec<u8>>);

    impl FileSource for Folder
    {
        fn read_loose(&self, _file_name: &str) -> Option<Result<Vec<u8>, String>>
        {
            return None;
        }

        fn list_root_archives(&self) -> Result<Vec<String>, String>
        {
            return Ok(self.0.keys().cloned().collect());
        }

        fn archive_len(&self, archive: &str) -> Result<Option<u64>, String>
        {
            return Ok(self.0.get(archive).map(|bytes| return bytes.len() as u64));
        }

        fn read_archive_range(&self, archive: &str, offset: u64, length: u64) -> Result<Vec<u8>, String>
        {
            let start = usize::try_from(offset).expect("a small file");
            let end = start.saturating_add(usize::try_from(length).expect("a small file"));
            let bytes = self.0.get(archive).and_then(|bytes| return bytes.get(start..end));
            return bytes.map(<[u8]>::to_vec).ok_or_else(|| return format!("{archive}: truncated range"));
        }
    }

    fn crib(handle: u64, x: f32) -> Vec<u8>
    {
        return zone(&[Placed { handle, parent: 0, kind: "crib", properties: vec![place(x, 1.0), text("ctg_object_name", "Crib")] }]);
    }

    fn game() -> Folder
    {
        let city = container_archive(&[
            ("streets", &[("a.czn_pc", crib(1, 10.0).as_slice()), ("a.clmesh_pc", b"a model")]),
            ("docks", &[("b.czn_pc", crib(2, 20.0).as_slice())]),
        ]);
        let expansion = container_archive(&[("show", &[("c.czn_pc", crib(3, 30.0).as_slice())])]);
        let texts = archive_of(&[(HOOD_TEXTS, string_table(&[("HOOD", "NAME")]).as_slice())], Keeping::Spaced);
        let named = [("sr3_city_0", city), ("dlc2", expansion), ("misc", texts)];
        return Folder(named.into_iter().map(|(name, bytes)| return (format!("cache/{name}.vpp_pc"), bytes)).collect());
    }

    #[test]
    fn the_city_is_read_from_every_container_and_from_the_expansions_that_are_there()
    {
        let game = game();
        let files = CityFiles::find(&game).expect("the folder of the Remastered");
        let city = read_city(&game, files).expect("the whole city");
        let numbers: Vec<u32> = city.places().iter().map(|place| return place.number).collect();
        assert_eq!(numbers, [1, 2, 3]);
        assert!(files.hood_texts(&game).expect("the texts").starts_with(&0xA84C_7F73_u32.to_le_bytes()));
    }

    #[test]
    fn a_folder_without_the_city_is_told_with_both_places()
    {
        let reason = CityFiles::find(&Folder(BTreeMap::new())).expect_err("no city");
        assert!(reason.contains("`cache/`") && reason.contains("`packfiles/pc/cache/`"), "{reason}");
    }

    #[test]
    fn a_zone_that_cannot_be_read_is_named()
    {
        let mut game = game();
        let broken = container_archive(&[("streets", &[("a.czn_pc", crib(1, 10.0).get(..0x60).expect("a part of it"))])]);
        game.0.insert("cache/sr3_city_0.vpp_pc".to_string(), broken);
        let files = CityFiles::find(&game).expect("the folder");
        let reason = read_city(&game, files).expect_err("a zone that is cut off");
        assert!(reason.contains("a.czn_pc") && reason.contains("streets"), "{reason}");
    }

    #[test]
    fn another_file_is_another_identity()
    {
        let game = game();
        let files = CityFiles::find(&game).expect("the folder");
        let before = city_identity(&game, files).expect("the identity");
        assert_eq!(before, city_identity(&game, files).expect("the same again"));
        let mut changed = game;
        changed.0.insert("cache/dlc3.vpp_pc".to_string(), container_archive(&[("clone", &[("d.czn_pc", crib(4, 1.0).as_slice())])]));
        assert_ne!(before, city_identity(&changed, files).expect("with another expansion"));
    }
}
