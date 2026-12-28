//! `saves raw`: hex/text raw view with field colours, diff and optional HTML.

use crate::capabilities::raw_view::RawView;
use crate::prelude::{AppError, Path, PathBuf, fs, write_bytes_atomic};
use crate::workspace::save_editing::route::{load_route, unread_save_error};
use crate::workspace::save_editing::display::display_value;
use super::diff::not_comparable;
use super::{GAME_FLAG, game_flag_value, print_json_report, usage_error};

struct RawArguments
{
    path: PathBuf,
    game: Option<PathBuf>,
    diff: Option<PathBuf>,
    html: Option<PathBuf>,
    json: bool,
}

pub(super) fn handle_save_raw_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let arguments = parse_raw_arguments(arguments)?;
    let bytes = fs::read(&arguments.path)
        .map_err(|err| AppError::Usage(format!("read save file {}: {err}", arguments.path.display())))?;
    let Some(route) = load_route(&arguments.path, &bytes, arguments.game.as_deref())? else
    {
        return Err(unread_save_error(&arguments.path, bytes.len(), arguments.game.as_deref()));
    };
    let annotated = route.interpret(&bytes)?;
    let view_bytes = route.decode_bytes(&bytes)?;
    let view = match &arguments.diff
    {
        Some(diff_path) =>
        {
            let right_bytes = fs::read(diff_path).map_err(|err| {
                AppError::Usage(format!("read diff save file {}: {err}", diff_path.display()))
            })?;
            let Some(right_route) =
                load_route(diff_path, &right_bytes, arguments.game.as_deref())?
            else
            {
                return Err(unread_save_error(diff_path, right_bytes.len(), arguments.game.as_deref()));
            };
            if route.package.id != right_route.package.id || route.save_format_id() != right_route.save_format_id()
            {
                return Err(not_comparable(&arguments.path, diff_path));
            }
            let right_annotated = right_route.interpret(&right_bytes)?;
            let right_view_bytes = right_route.decode_bytes(&right_bytes)?;
            RawView::build_with_diff(
                view_bytes,
                annotated,
                &right_view_bytes,
                &right_annotated,
            )
        }
        None => RawView::build(view_bytes, annotated),
    };
    if let Some(html_path) = &arguments.html
    {
        let title = format!("Raw view: {}", arguments.path.display());
        let html = view.html(&title);
        write_bytes_atomic(html_path, html.as_bytes())?;
        println!("html: {}", html_path.display());
        if arguments.json
        {
            let summary = raw_summary_json(&view, &arguments.path, Some(html_path));
            print_json_report(&summary)?;
        }
        else
        {
            print_summary(&view, &arguments.path);
        }
        return Ok(());
    }
    if arguments.json
    {
        let summary = raw_summary_json(&view, &arguments.path, None);
        print_json_report(&summary)?;
        return Ok(());
    }
    print_raw_human(&view, &arguments.path);
    return Ok(());
}

fn parse_raw_arguments(arguments: Vec<String>) -> Result<RawArguments, AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut diff: Option<PathBuf> = None;
    let mut html: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--diff" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("saves raw --diff requires a save file"));
                };
                diff = Some(PathBuf::from(value));
            }
            "--html" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("saves raw --html requires an output path"));
                };
                html = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves raw takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves raw needs a save file"))?;
    return Ok(RawArguments {
        path,
        game,
        diff,
        html,
        json,
    });
}

fn raw_summary_json(view: &RawView, path: &Path, html: Option<&Path>) -> serde_json::Value
{
    let checksum = view.annotated.checksum.as_ref().map(|checksum| {
        serde_json::json!({
            "algorithm": checksum.algorithm,
            "stored": checksum.stored,
            "recomputed": checksum.recomputed,
            "verified": checksum.verified,
            "covers": {"from": checksum.covers.from, "to": checksum.covers.to},
            "store": {"from": checksum.store.from, "to": checksum.store.to},
        })
    });
    let diff = view.diff.as_ref().map(|diff| {
        serde_json::json!({
            "changed_ranges": diff.changed_ranges.iter().map(|range| serde_json::json!({"from": range.from, "to": range.to})).collect::<Vec<_>>(),
            "changed_fields": diff.changed_fields.iter().map(|field| serde_json::json!({
                "path": field.path,
                "offset": field.offset,
                "length": field.length,
                "left": field.left,
                "right": field.right,
            })).collect::<Vec<_>>(),
            "changed_unmapped_ranges": diff.changed_unmapped_ranges.iter().map(|range| serde_json::json!({"from": range.from, "to": range.to})).collect::<Vec<_>>(),
        })
    });
    return serde_json::json!({
        "file": path.display().to_string(),
        "format": view.annotated.format,
        "bytes": view.bytes.len(),
        "fields": view.annotated.fields.len(),
        "checksum": checksum,
        "diff": diff,
        "html": html.map(|path| path.display().to_string()),
    });
}

fn print_summary(view: &RawView, path: &Path)
{
    println!("save: {}", path.display());
    println!(
        "format: {}, {} byte(s), {} field(s)",
        view.annotated.format,
        view.bytes.len(),
        view.annotated.fields.len()
    );
    if let Some(checksum) = &view.annotated.checksum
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
    if let Some(diff) = &view.diff
    {
        print_diff(diff);
    }
}

fn print_diff(diff: &crate::capabilities::raw_view::RawDiff)
{
    println!(
        "diff: left {} byte(s), right {} byte(s), {} changed range(s)",
        diff.left_len,
        diff.right_len,
        diff.changed_ranges.len()
    );
    for range in &diff.changed_ranges
    {
        println!("  changed {:#x}..{:#x}", range.from, range.to);
    }
    for field in &diff.changed_fields
    {
        let left = field.left.as_ref().map_or_else(|| "(absent)".to_string(), display_value);
        let right = field.right.as_ref().map_or_else(|| "(absent)".to_string(), display_value);
        println!("  field {}: {} -> {}", field.path, left, right);
    }
    for range in &diff.changed_unmapped_ranges
    {
        println!("  changed unmapped {:#x}..{:#x}", range.from, range.to);
    }
}

fn print_raw_human(view: &RawView, path: &Path)
{
    print_summary(view, path);
    for row in &view.rows
    {
        let hex: Vec<String> = row.bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        println!("{:08x}  {:<47}  {}", row.offset, hex.join(" "), row.ascii);
    }
}
