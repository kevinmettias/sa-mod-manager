//! Finding the package layout that reads a save, and reading a save through it.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::progress::{ItemFields, ProgressLayout, load_progress_of};
use crate::capabilities::save_sheet::figure;
use crate::capabilities::save_layout::{FittedPreset, SaveFormat, SaveLayout, Transfer, parse_save_layout, unique_package_layout, wrong_size_for_name};
use crate::capabilities::package_store::{PackageSet, platform_packages};
use crate::capabilities::{
    AnnotatedLayout, PackageOutcome, PackageRoots, UsedPackage, platform_package_roots,
};
use crate::prelude::{AppError, Path, PathBuf, fs};

/// What a saves command (`inspect`, `get`, `patch`) does with a file.
pub enum SaveCommandRoute
{
    /// Interpret the file through its package's routed save-layout format.
    Interpreter(SaveRoute),
    /// Keep the game's built-in save reader (a format without `route = true`).
    PackageReader,
}

/// One loaded package's save format matched to a save file.
pub struct SaveRoute
{
    layout: SaveLayout,
    format_id: String,
    pub package: UsedPackage,
    codecs: CodecSet,
    codec_root: PathBuf,
}

impl SaveRoute
{
    pub fn save_format_id(&self) -> &str
    {
        return &self.format_id;
    }

    fn save_format(&self) -> Result<&SaveFormat, AppError>
    {
        let Some(save_format) = self
            .layout
            .formats()
            .iter()
            .find(|format| format.id() == self.format_id)
        else
        {
            return Err(AppError::Tool(format!(
                "the save layout does not declare format `{}`",
                self.format_id
            )));
        };
        return Ok(save_format);
    }

    /// Interpret save bytes with the matched format, recording the package used.
    pub fn interpret(&self, bytes: &[u8]) -> Result<AnnotatedLayout, AppError>
    {
        let save_format = self.save_format()?;
        let mut annotated = save_format
            .interpret_with_codecs(bytes, &self.codecs, &self.codec_root)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)))?;
        annotated.package = Some(self.package.clone());
        return Ok(annotated);
    }

    /// Every field with its value as it is shown, by its address.
    pub fn named_values(&self, bytes: &[u8]) -> Result<Vec<(String, String)>, AppError>
    {
        let annotated = self.interpret(bytes)?;
        return Ok(annotated.fields.iter().map(|field| return (field.path.clone(), field.shown())).collect());
    }

    /// Whether the package's codec reads the file, and checks it, first.
    pub fn is_decoded(&self) -> bool
    {
        return self.save_format().is_ok_and(SaveFormat::is_decoded);
    }

    /// Which fields of an interpreted save hold which checklist items.
    pub fn item_fields(&self, annotated: &AnnotatedLayout) -> Result<ItemFields, AppError>
    {
        let progress = load_progress_of(annotated, &self.codec_root)?;
        return Ok(progress.map_or_else(ItemFields::default, |progress| return ItemFields::read(&progress, annotated)));
    }

    /// The checklist of the route's package as it applies to a save that was
    /// read with it.
    pub fn progress_of(&self, annotated: &AnnotatedLayout) -> Result<Option<ProgressLayout>, AppError>
    {
        return load_progress_of(annotated, &self.codec_root);
    }

    /// The package's presets that find something to set in an interpreted save.
    pub fn presets_for(&self, annotated: &AnnotatedLayout) -> Result<Vec<FittedPreset>, AppError>
    {
        return self.save_format()?.presets_for(annotated);
    }

    /// How each field of an interpreted save goes over to another save.
    pub fn transfers(&self, annotated: &AnnotatedLayout) -> Result<Vec<Transfer>, AppError>
    {
        return Ok(self.save_format()?.transfers(annotated));
    }

    /// Interpret bytes that [`Self::decode_bytes`] returned.
    pub(crate) fn interpret_decoded(&self, bytes: &[u8]) -> Result<AnnotatedLayout, AppError>
    {
        return self
            .save_format()?
            .interpret(bytes)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)));
    }

    /// Decode a save body for viewing through the route's codec, if any.
    pub fn decode_bytes(&self, bytes: &[u8]) -> Result<Vec<u8>, AppError>
    {
        let save_format = self.save_format()?;
        return save_format
            .decode_bytes(bytes, &self.codecs, &self.codec_root)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)));
    }

    /// The save file for edited bytes that [`Self::decode_bytes`] returned.
    pub(crate) fn encode_bytes(&self, bytes: Vec<u8>) -> Result<Vec<u8>, AppError>
    {
        let save_format = self.save_format()?;
        return save_format
            .encode_bytes(bytes, &self.codecs, &self.codec_root)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)));
    }

    /// Recompute the format's checksum over edited bytes and store it.
    pub fn write_checksum(&self, bytes: &mut [u8]) -> Result<u32, AppError>
    {
        let save_format = self.save_format()?;
        return save_format
            .write_checksum(bytes)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)));
    }
}

/// Pick the matching format out of one parsed package layout.
pub fn route_from_layout(
    layout: SaveLayout,
    file_name: &str,
    size: u64,
    package: UsedPackage,
) -> Option<SaveRoute>
{
    return route_from_layout_matching(layout, file_name, size, package, false);
}

fn route_from_layout_matching(
    layout: SaveLayout,
    file_name: &str,
    size: u64,
    package: UsedPackage,
    routed_only: bool,
) -> Option<SaveRoute>
{
    let save_format = layout.match_file(file_name, size)?;
    if routed_only && !save_format.is_routed()
    {
        return None;
    }
    let format_id = save_format.id().to_string();
    return Some(SaveRoute {
        layout,
        format_id,
        package,
        codecs: CodecSet::default(),
        codec_root: PathBuf::new(),
    });
}

/// The folder a codec reads the game's own files from, such as the executable
/// that holds a save key: the game named by the caller, or the default one.
fn codec_root_for_saves(game: Option<&Path>) -> PathBuf
{
    let install_root = game.map_or_else(
        crate::settings::default_game_root,
        |root| return crate::game::install_root_for(root),
    );
    return crate::workspace::active_environment_root(&install_root);
}

/// The layout route for a file, or `None` when no loaded package describes it.
/// With `game`, the packages of other games than the one there are left out.
// multi-match-resolution: package save layout routing
pub fn load_route(
    path: &Path,
    bytes: &[u8],
    game: Option<&Path>,
) -> Result<Option<SaveRoute>, AppError>
{
    let file_name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let size = u64::try_from(bytes.len())
        .map_err(|_| AppError::Usage("save file is too large".to_string()))?;
    let packages = packages_for_game(game)?;
    return route_from_loaded_packages(&packages, &file_name, size, false, game);
}

fn packages_for_game(game: Option<&Path>) -> Result<PackageSet, AppError>
{
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Usage("the package folders could not be read".to_string()))?;
    return Ok(match game
    {
        Some(root) => packages.for_game_root(root),
        None => packages,
    });
}

fn route_from_loaded_packages(
    packages: &PackageSet,
    file_name: &str,
    size: u64,
    routed_only: bool,
    game: Option<&Path>,
) -> Result<Option<SaveRoute>, AppError>
{
    let Some((record, layout)) = unique_package_layout(packages, file_name, size)? else
    {
        return Ok(None);
    };
    let PackageOutcome::Loaded(package) = &record.outcome else
    {
        return Ok(None);
    };
    let used = UsedPackage {
        id: record.id.clone(),
        version: package.version.clone(),
        content_identity: package.content_identity.clone(),
    };
    let Some(mut route) = route_from_layout_matching(layout, file_name, size, used, routed_only) else
    {
        return Ok(None);
    };
    route.codec_root = codec_root_for_saves(game);
    route.codecs = packages.codecs_of(&record.id);
    return Ok(Some(route));
}

/// Resolve what `inspect`, `get` and `patch` do with `path`: the interpreter
/// for a format with `route = true`, the package's built-in reader for an
/// unrouted format, or a refusal that names the package and roots searched.
/// With `game`, the packages of other games than the one there are left out.
// multi-match-resolution: package save layout routing
pub fn resolve_save_command_route(
    path: &Path,
    bytes: &[u8],
    game: Option<&Path>,
) -> Result<SaveCommandRoute, AppError>
{
    let file_name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let size = u64::try_from(bytes.len())
        .map_err(|_| AppError::Usage("save file is too large".to_string()))?;
    let roots = platform_package_roots()?;
    let packages = packages_for_game(game)?;
    if let Some(route) = route_from_loaded_packages(&packages, &file_name, size, true, game)?
    {
        return Ok(SaveCommandRoute::Interpreter(route));
    }
    let Some((_, layout)) = unique_package_layout(&packages, &file_name, size)? else
    {
        if let Some(cut_off) = cut_off_error(path, size)
        {
            return Err(cut_off);
        }
        return Err(match game
        {
            Some(root) => unmatched_game_save_error(path, root),
            None => unmatched_save_error(path, &roots, &file_name, size),
        });
    };
    if layout.match_file(&file_name, size).is_some_and(|format| return format.is_routed())
    {
        return Err(AppError::Tool(format!(
            "save file `{file_name}` matches a routed format but no loaded package could provide it"
        )));
    }
    return Ok(SaveCommandRoute::PackageReader);
}

/// What to do about a file that no package knows by its name and size.
const OPEN_ANOTHER: &str =
    "open the file that the game wrote, or a copy that still has that file's name in its own";

/// What to say when no loaded package reads a save of so many bytes, or not the package of
/// `game` where one is named.
pub fn unread_save_error(path: &Path, size: usize, game: Option<&Path>) -> AppError
{
    let size = u64::try_from(size).unwrap_or(u64::MAX);
    return cut_off_error(path, size).unwrap_or_else(|| {
        return match game
        {
            Some(root) => unmatched_game_save_error(path, root),
            None => AppError::Usage(format!(
                "no loaded game package knows a save with the name and size of {}; {OPEN_ANOTHER}",
                path.display()
            )),
        };
    });
}

/// The error for a file with the name of a save but not its size.
pub fn cut_off_error(path: &Path, size: u64) -> Option<AppError>
{
    let name = path.file_name()?.to_string_lossy();
    let (_, expected) = wrong_size_for_name(&platform_packages()?, &name, size)?;
    return Some(AppError::Usage(format!("{} {}", path.display(), what_the_size_says(size, expected))));
}

/// Why a file of so many bytes is no save whole, and what to do about it. A game writes a
/// save from its beginning, so one that it could not finish is too short and never too long.
fn what_the_size_says(size: u64, expected: u64) -> String
{
    const RESTORE: &str = "restore an earlier copy from the save history, or open another file";
    let [has, whole] = [size, expected].map(|bytes| return figure(&bytes.to_string()));
    return match size
    {
        0 => format!("is empty, so the game did not get to write it; {RESTORE}"),
        size if size < expected => format!("has {has} bytes and a whole save has {whole}, so it was cut off; {RESTORE}"),
        _ => format!("has {has} bytes and a save of this name has {whole}, so it is another file under that name; open the file that the game wrote"),
    };
}

fn unmatched_game_save_error(path: &Path, game: &Path) -> AppError
{
    return AppError::Usage(format!(
        "the game at {} has no save with the name and size of {}; {OPEN_ANOTHER}",
        game.display(),
        path.display()
    ));
}

fn unmatched_save_error(path: &Path, roots: &PackageRoots, file_name: &str, size: u64) -> AppError
{
    let candidates = candidate_packages(roots, file_name, size);
    let searched = package_roots_description(roots);
    if !candidates.is_empty()
    {
        return AppError::Usage(format!(
            "{} is a save of the package `{}`, which is not loaded; package roots searched: {searched}",
            path.display(),
            candidates.join("`, `")
        ));
    }
    return AppError::Usage(format!(
        "no loaded game package knows a save with the name and size of {}; {OPEN_ANOTHER}; package roots searched: {searched}",
        path.display()
    ));
}

fn candidate_packages(roots: &PackageRoots, file_name: &str, size: u64) -> Vec<String>
{
    let mut candidates = Vec::new();
    for root in roots
        .configured
        .iter()
        .chain(std::iter::once(&roots.installed))
        .chain(std::iter::once(&roots.bundled))
    {
        let Ok(entries) = fs::read_dir(root) else
        {
            continue;
        };
        for entry in entries.flatten()
        {
            let directory = entry.path();
            if !directory.is_dir()
            {
                continue;
            }
            let layout_path = directory.join("save-layout.toml");
            let Ok(text) = fs::read_to_string(&layout_path) else
            {
                continue;
            };
            let Ok(layout) = parse_save_layout(&text) else
            {
                continue;
            };
            if layout.match_file(file_name, size).is_some()
            {
                if let Some(name) = entry.file_name().to_str()
                {
                    candidates.push(name.to_string());
                }
            }
        }
    }
    candidates.sort();
    candidates.dedup();
    return candidates;
}

fn package_roots_description(roots: &PackageRoots) -> String
{
    let configured = if roots.configured.is_empty()
    {
        "none".to_string()
    }
    else
    {
        roots
            .configured
            .iter()
            .map(|root| return root.display().to_string())
            .collect::<Vec<String>>()
            .join(", ")
    };
    return format!(
        "configured [{configured}], installed {}, bundled {}",
        roots.installed.display(),
        roots.bundled.display()
    );
}

#[cfg(test)]
mod tests
{
    use super::what_the_size_says;

    #[test]
    fn a_file_that_is_no_whole_save_is_told_by_its_size()
    {
        let told = |size: u64| return what_the_size_says(size, 202_752);
        assert!(told(0).starts_with("is empty") && told(0).contains("restore an earlier copy"));
        assert!(told(100_000).starts_with("has 100,000 bytes and a whole save has 202,752, so it was cut off"));
        let other = told(1_982_878);
        assert!(other.contains("another file under that name") && !other.contains("cut off"), "a game never writes too much: {other}");
    }
}
