//! `saves layout` and the package save-layout routing shared by the saves commands.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::save_layout::annotated::Endian;
use crate::capabilities::save_layout::{SaveFormat, SaveLayout};
use crate::capabilities::{
    AnnotatedLayout, PackageOutcome, UsedPackage, load_packages, parse_save_layout,
    platform_package_roots,
};
use crate::prelude::{AppError, Path, PathBuf, fs};
use super::{print_json_report, usage_error};

/// One loaded package's save format matched to a save file.
pub(super) struct SaveRoute
{
    layout: SaveLayout,
    format_id: String,
    pub(super) package: UsedPackage,
    codecs: CodecSet,
    codec_root: PathBuf,
}

impl SaveRoute
{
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
    pub(super) fn interpret(&self, bytes: &[u8]) -> Result<AnnotatedLayout, AppError>
    {
        let save_format = self.save_format()?;
        let mut annotated = save_format
            .interpret_with_codecs(bytes, &self.codecs, &self.codec_root)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)))?;
        annotated.package = Some(self.package.clone());
        return Ok(annotated);
    }

    /// Decode a save body for viewing through the route's codec, if any.
    pub(super) fn decode_bytes(&self, bytes: &[u8]) -> Result<Vec<u8>, AppError>
    {
        let save_format = self.save_format()?;
        return save_format
            .decode_bytes(bytes, &self.codecs, &self.codec_root)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)));
    }

    /// Recompute the format's checksum over edited bytes and store it.
    pub(super) fn write_checksum(&self, bytes: &mut [u8]) -> Result<u32, AppError>
    {
        let save_format = self.save_format()?;
        return save_format
            .write_checksum(bytes)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", self.package.id)));
    }
}

/// Pick the matching format out of one parsed package layout.
pub(super) fn route_from_layout(
    layout: SaveLayout,
    file_name: &str,
    size: u64,
    package: UsedPackage,
) -> Option<SaveRoute>
{
    let format_id = layout.match_file(file_name, size)?.id().to_string();
    return Some(SaveRoute {
        layout,
        format_id,
        package,
        codecs: CodecSet::new(),
        codec_root: PathBuf::new(),
    });
}

fn codec_root_for_saves() -> PathBuf
{
    let install_root = crate::settings::default_game_root();
    return crate::workspace::active_environment_root(&install_root);
}

/// Load the package layouts and return the route whose format matches the file.
pub(super) fn load_route(path: &Path, bytes: &[u8]) -> Result<Option<SaveRoute>, AppError>
{
    let file_name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let size = u64::try_from(bytes.len())
        .map_err(|_| AppError::Usage("save file is too large".to_string()))?;
    let roots = platform_package_roots()?;
    let packages = load_packages(&roots)?;
    for record in packages.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        let layout_path = record.directory.join("save-layout.toml");
        if !layout_path.is_file()
        {
            continue;
        }
        let text = fs::read_to_string(&layout_path)
            .map_err(|err| AppError::Usage(format!("read {}: {err}", layout_path.display())))?;
        let layout = parse_save_layout(&text)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        let used = UsedPackage {
            id: record.id.clone(),
            version: package.version.clone(),
            content_identity: package.content_identity.clone(),
        };
        if let Some(mut route) = route_from_layout(layout, &file_name, size, used)
        {
            route.codec_root = codec_root_for_saves();
            if let Some(resolved) = packages.resolved(&record.id)
                && let Some(spec) = &resolved.codecs
            {
                for external in &spec.codecs
                {
                    route.codecs.declare_external(external.id.clone());
                }
            }
            return Ok(Some(route));
        }
    }
    return Ok(None);
}

pub(super) fn handle_save_layout_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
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
    let annotated = interpret_save(&path)?;
    if json
    {
        print_json_report(&annotated)?;
        return Ok(());
    }
    print_layout(&annotated, &path);
    return Ok(());
}

fn interpret_save(path: &Path) -> Result<AnnotatedLayout, AppError>
{
    let bytes = fs::read(path)
        .map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
    let Some(route) = load_route(path, &bytes)? else
    {
        return Err(AppError::Usage(format!(
            "no loaded package save layout matches {}",
            path.display()
        )));
    };
    return route.interpret(&bytes);
}

pub(super) fn print_layout(layout: &AnnotatedLayout, path: &Path)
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
            "field: {} {:#x}..{:#x} {} = {}",
            field.path,
            field.offset,
            field.offset.saturating_add(field.length),
            field.kind.name(),
            display_value(&field.value)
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

fn endian_name(endian: Endian) -> &'static str
{
    return match endian
    {
        Endian::Little => "little-endian",
        Endian::Big => "big-endian",
    };
}
