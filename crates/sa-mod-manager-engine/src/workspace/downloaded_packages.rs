//! The packages that lie in a folder, such as the one a browser saves into.

use super::known_folder::{KnownFolder, known_folder};
use crate::model::{MultiVolumePart, multi_volume_part};
use crate::prelude::*;
use std::time::SystemTime;

/// A package in the folder.
#[derive(Clone, Debug)]
pub struct DownloadedPackage
{
    pub path: PathBuf,
    /// Its name as the library would call it.
    pub title: String,
    pub bytes: u64,
    pub modified: Option<SystemTime>,
    /// Whether the library has it already.
    pub is_known: bool,
}

/// The folder that Windows saves downloads into.
pub fn downloads_folder() -> Option<PathBuf>
{
    return known_folder(KnownFolder::Downloads);
}

/// The name of an archive without what tells the parts of one from each other.
fn own_name(stem: &str) -> &str
{
    let Some((name, end)) = stem.rsplit_once('.') else
    {
        return stem;
    };
    let end = end.to_ascii_lowercase();
    let is_part = end.strip_prefix("part").is_some_and(|number| return !number.is_empty() && number.chars().all(|sign| return sign.is_ascii_digit()));
    return if is_part || matches!(end.as_str(), "7z" | "zip") { name } else { stem };
}

/// The packages in `folder`, the newest first. Folders in it are not looked into, and
/// of an archive in several parts only the first is listed.
pub fn packages_in_folder(game_root: &Path, folder: &Path) -> Result<Vec<DownloadedPackage>, AppError>
{
    let known = super::vortex::existing_package_paths(game_root);
    let entries = fs::read_dir(folder).with_context(|| format!("read the folder {}", folder.display()))?;
    let mut packages = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        let Ok(about) = entry.metadata() else
        {
            continue;
        };
        let is_later_part = matches!(multi_volume_part(&path), MultiVolumePart::Later(_));
        if !about.is_file() || is_later_part || PackageKind::from_path(&path).is_none()
        {
            continue;
        }
        let id = package_id(&path);
        let has_id = state_directory(game_root).join("mods").join(&id).join("mod.json").is_file();
        packages.push(DownloadedPackage {
            title: humanize_mod_name(own_name(&path.file_stem().unwrap_or_default().to_string_lossy())),
            bytes: about.len(),
            modified: about.modified().ok(),
            is_known: has_id || known.contains(&normalize_path(&path.display().to_string()).to_ascii_lowercase()),
            path,
        });
    }
    packages.sort_by(|left, right| return right.modified.cmp(&left.modified).then_with(|| return left.title.cmp(&right.title)));
    return Ok(packages);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;

    #[test]
    fn the_folder_lists_packages_and_nothing_else_the_newest_first()
    {
        let root = test_fixture_root("downloaded-packages");
        let folder = root.join("downloads");
        fs::create_dir_all(folder.join("unpacked.zip")).expect("a folder that is called like an archive");
        for name in ["wet_roads.zip", "BigHD.part1.rar", "BigHD.part2.rar", "photo.png", "half.zip.crdownload"]
        {
            fs::write(folder.join(name), b"x").expect("write fixture");
        }
        let older = SystemTime::now() - std::time::Duration::from_secs(600);
        fs::File::options().write(true).open(folder.join("wet_roads.zip")).expect("open").set_modified(older).expect("set the time");
        let game_root = root.join("game");
        let known = state_directory(&game_root).join("mods").join("wet_roads");
        fs::create_dir_all(&known).expect("create fixture");
        fs::write(known.join("mod.json"), r#"{"version":1,"id":"wet_roads","package":"D:/elsewhere/wet_roads.zip"}"#).expect("write fixture");

        let packages = packages_in_folder(&game_root, &folder).expect("list");
        let listed: Vec<(&str, bool)> = packages.iter().map(|package| return (package.title.as_str(), package.is_known)).collect();
        assert_eq!(listed, [("Big HD", false), ("Wet Roads", true)]);
        assert!(packages_in_folder(&game_root, &root.join("nowhere")).is_err());
        fs::remove_dir_all(&root).expect("clean up");
    }
}
