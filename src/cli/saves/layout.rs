//! `saves layout` and the package save-layout routing shared by the saves commands.
use crate::workspace::save_editing::display::display_field;
use crate::workspace::save_editing::route::{SaveRoute, load_route, unmatched_game_save_error};
use crate::capabilities::progress::{ItemFields, items_label};
use crate::capabilities::save_layout::annotated::Endian;
use crate::capabilities::AnnotatedLayout;
use crate::prelude::{AppError, Path, PathBuf, fs};
use super::{GAME_FLAG, game_flag_value, print_json_report, usage_error};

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

fn endian_name(endian: Endian) -> &'static str
{
    return match endian
    {
        Endian::Little => "little-endian",
        Endian::Big => "big-endian",
    };
}
