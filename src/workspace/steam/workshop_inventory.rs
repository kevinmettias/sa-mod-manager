//! Installed Steam Workshop items from Steam's own workshop manifest, and their text report.

use crate::prelude::{AppError, Path, Serialize};
use std::fs;
use super::{quoted_tokens, KEY_VALUE_TOKENS};

/// Read Steam's installed-item manifest for one app. Steam owns the item list;
/// the manager only reports it, so a future import can reference the same
/// content Steam downloads instead of mirroring subscription state.
pub(crate) fn collect_workshop_inventory(
    library: &Path,
    app_id: &str,
) -> Result<WorkshopInventory, AppError>
{
    let steamapps = library.join("steamapps");
    let manifest = steamapps
        .join("workshop")
        .join(format!("appworkshop_{app_id}.acf"));
    let text = fs::read_to_string(&manifest).map_err(|err| {
        AppError::Usage(format!(
            "no readable workshop manifest for app {app_id} at {}: {err}",
            manifest.display()
        ))
    })?;
    let mut items = parse_workshop_items(&text);
    for item in &mut items
    {
        let content = steamapps
            .join("workshop")
            .join("content")
            .join(app_id)
            .join(&item.id);
        if content.is_dir()
        {
            item.content_folder = Some(content.display().to_string());
        }
    }
    items.sort_by(|left, right| left.id.cmp(&right.id));
    let total_bytes = items.iter().map(|item| item.bytes).sum();
    return Ok(WorkshopInventory {
        app_id: app_id.to_string(),
        library: library.display().to_string(),
        items,
        total_bytes,
    });
}

/// One installed Steam Workshop item from Steam's own manifest.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct WorkshopItem
{
    pub(crate) id: String,
    pub(crate) bytes: u64,
    pub(crate) updated_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) manifest: Option<String>,
    /// The downloaded content folder, when Steam has it on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) content_folder: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct WorkshopInventory
{
    pub(crate) app_id: String,
    pub(crate) library: String,
    pub(crate) items: Vec<WorkshopItem>,
    pub(crate) total_bytes: u64,
}

/// Entries of the `WorkshopItemsInstalled` block. Each item id owns a nested
/// block of `size`/`timeupdated`/`manifest` fields.
pub(super) fn parse_workshop_items(text: &str) -> Vec<WorkshopItem>
{
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut installed_depth = 0usize;
    let mut in_installed = false;
    let mut current: Option<WorkshopItem> = None;
    for raw in text.lines()
    {
        let line = raw.trim();
        if line.is_empty()
        {
            continue;
        }
        if line == "{"
        {
            depth = depth.saturating_add(1);
            continue;
        }
        let item_depth = installed_depth.saturating_add(1);
        if line == "}"
        {
            if in_installed && depth == item_depth
            {
                items.extend(current.take());
            }
            else if in_installed && depth == installed_depth
            {
                in_installed = false;
            }
            depth = depth.saturating_sub(1);
            continue;
        }
        let tokens = quoted_tokens(line);
        if !in_installed
        {
            if is_workshop_installed_header(depth, &tokens)
            {
                in_installed = true;
                installed_depth = depth.saturating_add(1);
            }
            continue;
        }
        if depth == installed_depth
            && let [id] = tokens.as_slice()
        {
            items.extend(current.take());
            current = Some(WorkshopItem {
                id: id.clone(),
                bytes: 0,
                updated_unix: 0,
                manifest: None,
                content_folder: None,
            });
            continue;
        }
        if depth == item_depth && tokens.len() >= KEY_VALUE_TOKENS
        {
            apply_workshop_field(current.as_mut(), &tokens);
        }
    }
    return items;
}

/// Whether a line opens the `WorkshopItemsInstalled` block.
pub(super) fn is_workshop_installed_header(depth: usize, tokens: &[String]) -> bool
{
    let at_workshop_level = depth == 1;
    let [name] = tokens else
    {
        return false;
    };
    return at_workshop_level && name.eq_ignore_ascii_case("WorkshopItemsInstalled");
}

/// Apply one `size`/`timeupdated`/`manifest` field line to the open item.
pub(super) fn apply_workshop_field(item: Option<&mut WorkshopItem>, tokens: &[String])
{
    let Some(item) = item else
    {
        return;
    };
    let [key, value, ..] = tokens else
    {
        return;
    };
    // dispatch-table: allow: steam workshop inventory field names
    match key.to_ascii_lowercase().as_str()
    {
        "size" => item.bytes = value.parse().unwrap_or(0),
        "timeupdated" => item.updated_unix = value.parse().unwrap_or(0),
        "manifest" => item.manifest = Some(value.clone()),
        _ =>
        {}
    }
}

/// Format one workshop inventory row for the text report.
pub(crate) fn workshop_item_line(item: &WorkshopItem) -> String
{
    let downloaded = if item.content_folder.is_some()
    {
        "downloaded"
    }
    else
    {
        "not downloaded"
    };
    return format!(
        "{}: {} byte(s), updated unix {} ({downloaded})",
        item.id, item.bytes, item.updated_unix
    );
}

/// Text rendering for `steam workshop`; the CLI handles only JSON.
pub(crate) fn render_workshop_inventory(inventory: &WorkshopInventory) -> String
{
    let mut rows = vec![format!(
        "workshop app {}: {} item(s), {} byte(s) in {}",
        inventory.app_id,
        inventory.items.len(),
        inventory.total_bytes,
        inventory.library
    )];
    for item in &inventory.items
    {
        rows.push(format!("  {}", workshop_item_line(item)));
    }
    return rows.join("
");
}
