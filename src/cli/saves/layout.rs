//! `saves layout`: interpret a save file with a loaded package's save-layout data.

use crate::capabilities::{
    AnnotatedLayout, PackageOutcome, UsedPackage, load_packages, parse_save_layout,
    platform_package_roots,
};
use crate::capabilities::save_layout::annotated::Endian;
use crate::prelude::{AppError, Path, PathBuf, fs};
use super::{print_json_report, usage_error};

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
        let Some(save_format) = layout.match_file(&file_name, size) else
        {
            continue;
        };
        let mut annotated = save_format
            .interpret(&bytes)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        annotated.package = Some(UsedPackage {
            id: record.id.clone(),
            version: package.version.clone(),
            content_identity: package.content_identity.clone(),
        });
        return Ok(annotated);
    }
    return Err(AppError::Usage(format!(
        "no loaded package save layout matches {}",
        path.display()
    )));
}

fn print_layout(layout: &AnnotatedLayout, path: &Path)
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
        let value = serde_json::to_string(&field.value).unwrap_or_default();
        println!(
            "field: {} {:#x}..{:#x} {} = {}",
            field.path,
            field.offset,
            field.offset.saturating_add(field.length),
            field.kind.name(),
            value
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

fn endian_name(endian: Endian) -> &'static str
{
    return match endian
    {
        Endian::Little => "little-endian",
        Endian::Big => "big-endian",
    };
}
