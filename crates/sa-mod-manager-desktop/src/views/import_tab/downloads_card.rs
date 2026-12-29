//! The packages in the folder that a browser saves into, the newest first. A click
//! brings one to the page.

use eframe::egui::{self, Align, CornerRadius, FontId, Layout, Rect, Sense, pos2, vec2};
use std::time::UNIX_EPOCH;
use super::ImportAsk;
use super::super::cards::{card, heading};
use super::super::chips::{badge, badge_width};
use super::super::compact_text::as_sentence;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, icon_button};
use super::super::mod_tile::cut;
use super::super::moments::ago;
use super::super::page_parts::{LongList, told};
use super::super::search_field::search_field;
use crate::prelude::{DownloadedPackage, human_bytes};
use crate::theme::{self, colors};
use crate::window::ImportTray;

const LINE_HEIGHT: f32 = 44.0;
const NAME_AT: f32 = 30.0;

/// How many packages are shown before somebody asks for all of them, and from how
/// many on there is a search.
const FIRST_PACKAGES: usize = 10;
const WITH_SEARCH: usize = 8;

const SEARCH_MARGINS: f32 = 58.0;

const KNOWN: &str = "In the library";
const BROUGHT: &str = "On this page";

pub(super) fn downloads_card(ui: &mut egui::Ui, tray: &mut ImportTray, asks: &mut Vec<ImportAsk>)
{
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        let own = tray.downloads.folder.clone();
        let title = match &own
        {
            None => "In your Downloads folder".to_string(),
            Some(folder) => format!("In {}", folder.file_name().map_or_else(|| return folder.display().to_string(), |name| return name.to_string_lossy().to_string())),
        };
        ui.horizontal(|ui| {
            heading(ui, Icon::Folder, hints::import::DOWNLOADS.named(&title));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::Edit, &hints::import::OTHER_FOLDER).clicked()
                {
                    asks.push(ImportAsk::OtherDownloads);
                }
                if own.is_some() && icon_button(ui, Icon::Undo, &hints::import::USUAL_FOLDER).clicked()
                {
                    asks.push(ImportAsk::UsualDownloads);
                }
            });
        });
        if let Some(reason) = &tray.downloads.failure
        {
            told(ui, &as_sentence(reason));
            return;
        }
        let Some((_, packages)) = &tray.downloads.packages else
        {
            ui.add(egui::Label::new(theme::muted(ui, "Reading the folder\u{2026}")).wrap()).explained(&hints::import::READING_FOLDER);
            return;
        };
        if packages.is_empty()
        {
            told(ui, "No package lies there. A download that ends while you are here is listed by itself.");
            return;
        }
        if packages.len() >= WITH_SEARCH
        {
            let width = ui.available_width() - SEARCH_MARGINS;
            search_field(ui, &mut tray.downloads.search, width, &hints::import::SEARCH_DOWNLOADS);
        }
        let words = tray.downloads.search.trim().to_lowercase();
        let is_found = |package: &&DownloadedPackage| {
            let file = package.path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            return words.split_whitespace().all(|word| return file.contains(word) || package.title.to_lowercase().contains(word));
        };
        let found: Vec<&DownloadedPackage> = packages.iter().filter(is_found).collect();
        if found.is_empty()
        {
            told(ui, "No download fits.");
        }
        let list = LongList::new(ui, "downloaded_packages", [found.len(), FIRST_PACKAGES]);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for package in found.into_iter().take(list.shown(ui))
            {
                let is_brought = tray.package(&package.path).is_some();
                if download_line(ui, package, is_brought)
                {
                    asks.push(ImportAsk::Bring(package.path.clone()));
                }
            }
        });
        list.more_button(ui);
    });
}

/// One package, with what is known without opening it. Tells whether it was clicked.
fn download_line(ui: &mut egui::Ui, package: &DownloadedPackage, is_brought: bool) -> bool
{
    let file = package.path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let (area, line) = ui.push_id(&package.path, |ui| return ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click())).inner;
    line.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &package.title));
    let colors = colors(ui);
    let is_near = line.hovered() || line.has_focus();
    if is_near
    {
        let fill = theme::mixed(colors.surface, colors.hovered, 0.6);
        ui.painter().rect_filled(area.expand2(vec2(6.0, 0.0)), CornerRadius::same(theme::CONTROL_CORNER), fill);
    }
    let middle = area.center().y;
    let is_seen = is_brought || package.is_known;
    Icon::File.paint(ui.painter(), pos2(area.left() + 10.0, middle), 16.0, if is_seen { colors.faint } else { colors.muted });
    let mark = if is_brought { Some((BROUGHT, colors.accent)) } else { package.is_known.then_some((KNOWN, colors.done)) };
    let mark_room = mark.map_or(0.0, |(text, _)| return badge_width(ui, text) + 12.0);
    let room = area.width() - NAME_AT - mark_room;
    let left = area.left() + NAME_AT;
    let ink = if is_seen { colors.muted } else { colors.text };
    let upper = cut(ui, &package.title, theme::strong_font(ui.style(), theme::BODY_SIZE), ink, room);
    let saved = package.modified.and_then(|time| return time.duration_since(UNIX_EPOCH).ok()).map(|since| return ago(since.as_secs()));
    let size = human_bytes(package.bytes);
    let about = saved.map_or_else(|| return size.clone(), |saved| return format!("{saved}  \u{b7}  {size}"));
    let lower = cut(ui, &about, FontId::proportional(theme::SMALL_SIZE), colors.muted, room);
    ui.painter().galley(pos2(left, middle - upper.size().y + 1.0), upper, ink);
    ui.painter().galley(pos2(left, middle + 2.0), lower, colors.muted);
    if let Some((text, color)) = mark
    {
        let place = Rect::from_min_max(pos2(area.right() - mark_room, area.top()), area.max);
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(Layout::right_to_left(Align::Center)));
        badge(&mut side, text, color);
    }
    let state = match (is_brought, package.is_known)
    {
        (true, _) => "\nIt is on this page already, and a click shows it",
        (false, true) => "\nIts mod is in the library already",
        (false, false) => "",
    };
    let said = hints::import::DOWNLOAD.named(&package.title).now(format!("{file}\n{about}{state}"));
    return line.on_hover_cursor(egui::CursorIcon::PointingHand).explained(said).clicked();
}
