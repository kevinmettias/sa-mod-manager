//! `saves layout` and the package save-layout routing shared by the saves commands.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::progress::{ItemFields, count_changes, items_label, load_progress_of};
use crate::capabilities::save_layout::annotated::{AnnotatedField, Endian};
use crate::capabilities::save_layout::{SaveFormat, SaveLayout, parse_save_layout, unique_package_layout};
use crate::capabilities::package_store::PackageSet;
use crate::capabilities::{
    AnnotatedLayout, PackageOutcome, PackageRoots, UsedPackage, load_packages, platform_package_roots,
};
use crate::prelude::{AppError, BTreeMap, Path, PathBuf, fs};
use super::{GAME_FLAG, game_flag_value, print_json_report, usage_error};

/// What a saves command (`inspect`, `get`, `patch`) does with a file.
pub(crate) enum SaveCommandRoute
{
    /// Interpret the file through its package's routed save-layout format.
    Interpreter(SaveRoute),
    /// Keep the game's built-in save reader (a format without `route = true`).
    PackageReader,
}

/// One loaded package's save format matched to a save file.
pub(crate) struct SaveRoute
{
    layout: SaveLayout,
    format_id: String,
    pub(crate) package: UsedPackage,
    codecs: CodecSet,
    codec_root: PathBuf,
}

impl SaveRoute
{
    pub(crate) fn save_format_id(&self) -> &str { return &self.format_id; }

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
    pub(crate) fn interpret(&self, bytes: &[u8]) -> Result<AnnotatedLayout, AppError>
    {
        let save_format = self.save_format()?;
        let mut annotated = save_format
            .interpret_with_codecs(bytes, &self.codecs, &self.codec_root)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)))?;
        annotated.package = Some(self.package.clone());
        return Ok(annotated);
    }

    /// Whether the package's codec reads the file, and checks it, first.
    pub(crate) fn is_decoded(&self) -> bool
    {
        return self.save_format().is_ok_and(SaveFormat::is_decoded);
    }

    /// Which fields of an interpreted save hold which checklist items.
    pub(crate) fn item_fields(&self, annotated: &AnnotatedLayout) -> Result<ItemFields, AppError>
    {
        let progress = load_progress_of(annotated, &self.codecs, &self.codec_root)?;
        return Ok(progress.map_or_else(ItemFields::default, |progress| return ItemFields::read(&progress, annotated)));
    }

    /// How far the save's own totals of done items have to move with an edit,
    /// by the field of each. `edited` is what [`Self::decode_bytes`] returned,
    /// with the edits in it.
    pub(crate) fn count_changes(
        &self,
        before: &AnnotatedLayout,
        edited: &[u8],
    ) -> Result<BTreeMap<String, i64>, AppError>
    {
        let Some(progress) = load_progress_of(before, &self.codecs, &self.codec_root)? else
        {
            return Ok(BTreeMap::new());
        };
        let after = self
            .save_format()?
            .interpret(edited)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)))?;
        return Ok(count_changes(&progress, before, &after));
    }

    /// Decode a save body for viewing through the route's codec, if any.
    pub(crate) fn decode_bytes(&self, bytes: &[u8]) -> Result<Vec<u8>, AppError>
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
    pub(crate) fn write_checksum(&self, bytes: &mut [u8]) -> Result<u32, AppError>
    {
        let save_format = self.save_format()?;
        return save_format
            .write_checksum(bytes)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)));
    }
}

/// Pick the matching format out of one parsed package layout.
pub(crate) fn route_from_layout(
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
        codecs: CodecSet::new(),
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
pub(crate) fn load_route(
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
    let packages = packages_for_game(&platform_package_roots()?, game)?;
    return route_from_loaded_packages(&packages, &file_name, size, false, game);
}

fn packages_for_game(roots: &PackageRoots, game: Option<&Path>) -> Result<PackageSet, AppError>
{
    let packages = load_packages(roots)?;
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
    let catalogs = crate::capabilities::PackageCatalogs::from_packages(packages);
    route.codecs = CodecSet::from_catalogs(&catalogs);
    if let Some(resolved) = packages.resolved(&record.id)
        && let Some(spec) = &resolved.codecs
    {
        for external in &spec.codecs
        {
            route.codecs.declare_external(external);
        }
    }
    return Ok(Some(route));
}

/// Resolve what `inspect`, `get` and `patch` do with `path`: the interpreter
/// for a format with `route = true`, the package's built-in reader for an
/// unrouted format, or a refusal that names the package and roots searched.
/// With `game`, the packages of other games than the one there are left out.
// multi-match-resolution: package save layout routing
pub(crate) fn resolve_save_command_route(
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
    let packages = packages_for_game(&roots, game)?;
    if let Some(route) = route_from_loaded_packages(&packages, &file_name, size, true, game)?
    {
        return Ok(SaveCommandRoute::Interpreter(route));
    }
    let Some((_, layout)) = unique_package_layout(&packages, &file_name, size)? else
    {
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

fn unmatched_game_save_error(path: &Path, game: &Path) -> AppError
{
    return AppError::Usage(format!(
        "no save layout of the game at {} matches {}",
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
            "no loaded package save layout matches {}; package `{}` declares this save format but is not loaded; package roots searched: {searched}",
            path.display(),
            candidates.join("`, `")
        ));
    }
    return AppError::Usage(format!(
        "no loaded package save layout matches {}; no loaded package enables save metadata inspection or save codec editing; package roots searched: {searched}",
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

pub(super) fn handle_save_layout_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves layout takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves layout needs a save file"))?;
    let (annotated, route) = interpret_save(&path, game.as_deref())?;
    if json
    {
        print_json_report(&annotated)?;
        return Ok(());
    }
    print_layout(&annotated, &route.item_fields(&annotated)?, &path);
    return Ok(());
}

fn interpret_save(path: &Path, game: Option<&Path>) -> Result<(AnnotatedLayout, SaveRoute), AppError>
{
    let bytes = fs::read(path)
        .map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
    let Some(route) = load_route(path, &bytes, game)? else
    {
        return Err(game.map_or_else(
            || {
                return AppError::Usage(format!(
                    "no loaded package save layout matches {}",
                    path.display()
                ));
            },
            |root| return unmatched_game_save_error(path, root),
        ));
    };
    return Ok((route.interpret(&bytes)?, route));
}

pub(super) fn print_layout(layout: &AnnotatedLayout, items: &ItemFields, path: &Path)
{
    println!("save: {}", path.display());
    println!(
        "format: {} ({}, {} byte(s))",
        layout.format,
        endian_name(layout.endian),
        layout.file_size
    );
    if let Some(package) = &layout.package
    {
        println!(
            "package: {} {} {}",
            package.id, package.version, package.content_identity
        );
    }
    for anchor in &layout.anchors
    {
        println!(
            "anchor: {}[{}] at {:#x}",
            anchor.id, anchor.index, anchor.offset
        );
    }
    for field in &layout.fields
    {
        println!(
            "field: {} {:#x}..{:#x} {} = {}{}",
            field.path,
            field.offset,
            field.offset.saturating_add(field.length),
            field.kind.name(),
            display_field(field),
            items_label(items.at(&field.path)).map_or_else(String::new, |label| return format!("  ({label})"))
        );
    }
    for array in &layout.arrays
    {
        println!(
            "array: {} at {:#x}, {} element(s) of {} byte(s)",
            array.path, array.offset, array.count, array.stride
        );
    }
    for region in &layout.regions
    {
        println!(
            "region: {} {:#x}..{:#x}",
            region.path, region.from, region.to
        );
    }
    if let Some(checksum) = &layout.checksum
    {
        println!(
            "checksum: {} {:#010x} ({}) covers {:#x}..{:#x}",
            checksum.algorithm,
            checksum.stored,
            if checksum.verified { "ok" } else { "mismatch" },
            checksum.covers.from,
            checksum.covers.to
        );
    }
    for range in &layout.unmapped_ranges
    {
        println!("unmapped: {:#x}..{:#x}", range.from, range.to);
    }
}

/// Render a decoded field value the way the human save commands print it.
pub(super) fn display_value(value: &serde_json::Value) -> String
{
    return match value
    {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
}

/// Render one annotated field, giving a scaled numeric field the decimal
/// places its scale declares (`scale = 0.01` prints `61791.00`).
pub(crate) fn display_field(field: &AnnotatedField) -> String
{
    if let Some(scale) = field.scale
        && scale.is_finite()
        && scale > 0.0
        && let serde_json::Value::Number(number) = &field.value
        && let Some(value) = number.as_f64()
    {
        let decimals = scale_decimals(scale);
        return format!("{:.*}", decimals, value);
    }
    return display_value(&field.value);
}

fn scale_decimals(scale: f64) -> usize
{
    let text = format!("{scale:.10}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    return trimmed.split_once('.').map_or(0, |(_, fraction)| return fraction.len());
}

fn endian_name(endian: Endian) -> &'static str
{
    return match endian
    {
        Endian::Little => "little-endian",
        Endian::Big => "big-endian",
    };
}
