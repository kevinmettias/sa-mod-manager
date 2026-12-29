//! The packages that were brought to the page, with how far each has come.

use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, Rect, Sense, Vec2, pos2, vec2};
use super::{Around, ImportAsk, size_in_words};
use super::super::cards::card;
use super::super::compact_text::as_sentence;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::mod_tile::{cut, paint_mod_tile};
use super::super::page_parts::counted;
use crate::theme::{self, colors};
use crate::window::{ImportTray, KnownPackage, TrayPackage, TrayStep};

const LINE_HEIGHT: f32 = 54.0;
const TILE_SIDE: f32 = 36.0;
const NAME_AT: f32 = 54.0;

/// The room of the command and of the cross at the end of a line.
const COMMANDS: f32 = 128.0;

pub(super) fn brought_packages(ui: &mut egui::Ui, tray: &ImportTray, around: &Around, asks: &mut Vec<ImportAsk>)
{
    if tray.packages.is_empty()
    {
        return;
    }
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            let count = theme::strong(ui, counted(tray.packages.len(), "package", "packages"), theme::SUBTITLE_SIZE);
            ui.label(count).explained(&hints::import::PACKAGES);
            let is_over = |package: &&TrayPackage| return matches!(package.step, TrayStep::Done(_) | TrayStep::Refused(_));
            if tray.packages.iter().any(|package| return is_over(&package))
            {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.link("Clear the finished ones").explained(&hints::import::CLEAR_DONE).clicked()
                    {
                        asks.push(ImportAsk::PutDoneAway);
                    }
                });
            }
        });
        ui.add_space(4.0);
        for package in &tray.packages
        {
            let is_picked = tray.picked.as_ref() == Some(&package.path);
            ui.push_id(&package.path, |ui| package_line(ui, package, is_picked, around, asks));
        }
    });
}

fn package_line(ui: &mut egui::Ui, package: &TrayPackage, is_picked: bool, around: &Around, asks: &mut Vec<ImportAsk>)
{
    let (area, line) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click());
    let title = package.title();
    line.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_picked, &title));
    let colors = colors(ui);
    let middle = area.center().y;
    let is_near = ui.rect_contains_pointer(area) || line.has_focus();
    if is_picked || is_near
    {
        let fill = if is_picked { theme::mixed(colors.surface, colors.chosen, 0.7) } else { theme::mixed(colors.surface, colors.hovered, 0.6) };
        ui.painter().rect_filled(area.expand2(vec2(6.0, 0.0)), CornerRadius::same(theme::CONTROL_CORNER), fill);
    }
    let id = package.known.as_ref().map_or_else(|| return title.to_lowercase(), |known| return known.outline.mod_id.clone());
    let tile = Rect::from_center_size(pos2(area.left() + 4.0 + TILE_SIDE / 2.0, middle), Vec2::splat(TILE_SIDE));
    paint_mod_tile(ui, tile, [&id, &title], None, if matches!(package.step, TrayStep::Refused(_)) { 0.35 } else { 1.0 });

    let left = area.left() + NAME_AT;
    let room = area.right() - COMMANDS - left;
    let (words, ink) = state_in_words(package, around, colors.muted, [theme::ink(ui, colors.done), theme::ink(ui, colors.danger)]);
    let upper = cut(ui, &title, theme::strong_font(ui.style(), theme::BODY_SIZE), colors.text, room);
    let mut lower_left = left;
    ui.painter().galley(pos2(left, middle - upper.size().y - 0.5), upper, colors.text);
    // What is shared with other mods is worth a look before the import.
    let shared = package.known.as_ref().filter(|_| return package.is_ready()).and_then(|known| return shared_in_words(known, around));
    let lower = cut(ui, &words, FontId::proportional(theme::SMALL_SIZE), ink, room);
    let lower_top = middle + 2.0;
    lower_left += lower.size().x;
    ui.painter().galley(pos2(left, lower_top), lower, ink);
    if let Some(shared) = &shared
    {
        let ink = theme::ink(ui, colors.warning);
        let more = cut(ui, &format!("  \u{b7}  {shared}"), FontId::proportional(theme::SMALL_SIZE), ink, area.right() - COMMANDS - lower_left);
        ui.painter().galley(pos2(lower_left, lower_top), more, ink);
    }

    let place = Rect::from_min_max(pos2(area.right() - COMMANDS, area.top()), pos2(area.right(), area.bottom()));
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(Layout::right_to_left(Align::Center)));
    side.spacing_mut().item_spacing.x = 4.0;
    let is_on_its_way = matches!(package.step, TrayStep::Importing { .. });
    if !is_on_its_way && icon_button(&mut side, Icon::Close, &hints::import::PUT_AWAY).clicked()
    {
        asks.push(ImportAsk::PutAway(package.path.clone()));
    }
    match &package.step
    {
        TrayStep::Ready if !package.is_settled() =>
        {
            if labeled_button(&mut side, Icon::Eye, "Choose", Weight::Plain).explained(&hints::import::CHOOSE_PART).clicked()
            {
                asks.push(ImportAsk::Pick(package.path.clone()));
            }
        }
        TrayStep::Ready =>
        {
            let said = hints::import::IMPORT_ONE.now(format!("It will be on in {}", around.profile));
            if labeled_button(&mut side, Icon::Import, "Import", Weight::Plain).explained(said).clicked()
            {
                asks.push(ImportAsk::Import { path: package.path.clone(), switch_on: true });
            }
        }
        TrayStep::Waiting | TrayStep::Reading | TrayStep::Importing { .. } =>
        {
            side.spinner();
        }
        TrayStep::Asked { .. } =>
        {
            Icon::Clock.show(&mut side, 16.0, colors.muted);
        }
        TrayStep::Refused(_) =>
        {
            Icon::Warning.show(&mut side, 16.0, colors.danger);
        }
        TrayStep::Done(_) =>
        {
            Icon::Check.show(&mut side, 16.0, colors.done);
        }
    }
    let now: Vec<String> = [Some(words), shared.as_ref().map(|shared| return as_sentence(&format!("it {shared}"))), Some(package.path.display().to_string())]
        .into_iter()
        .flatten()
        .collect();
    let said = hints::import::PACKAGE_LINE.named(&title).now(now.join("\n"));
    if line.on_hover_cursor(egui::CursorIcon::PointingHand).explained(said).clicked()
    {
        asks.push(ImportAsk::Pick(package.path.clone()));
    }
}

/// How far a package has come, and the colour to say it in: `quiet`, or that of what
/// is done or of what went wrong.
fn state_in_words(package: &TrayPackage, around: &Around, quiet: Color32, [done, wrong]: [Color32; 2]) -> (String, Color32)
{
    return match &package.step
    {
        TrayStep::Waiting => ("Waits to be read".to_string(), quiet),
        TrayStep::Reading => ("Reading what it brings\u{2026}".to_string(), quiet),
        TrayStep::Ready =>
        {
            let known = package.known.as_ref();
            let size = known.map_or_else(String::new, |known| return size_in_words(known.outline.files.len(), known.bytes()));
            if known.is_some_and(|known| return known.needs_choice())
            {
                return (format!("{size}  \u{b7}  choose a part of it first"), quiet);
            }
            let is_again = known.is_some_and(|known| return known.outline.is_known);
            (if is_again { format!("{size}  \u{b7}  replaces the one you have") } else { size }, quiet)
        }
        TrayStep::Refused(reason) => (as_sentence(reason), wrong),
        TrayStep::Asked { .. } => (waiting_in_words(around), quiet),
        TrayStep::Importing { .. } => ("Importing\u{2026}".to_string(), quiet),
        TrayStep::Done(id) => match around.is_on(id)
        {
            Some(true) => (format!("In the library, and on in {}", around.profile), done),
            _ => ("In the library".to_string(), done),
        },
    };
}

/// What an import that was asked for waits for.
pub(super) fn waiting_in_words(around: &Around) -> String
{
    return match &around.waits_for
    {
        Some(task) => format!("Begins after {task}"),
        None => "Waits for its turn".to_string(),
    };
}

/// `shares 3 files with Better Cars`, or with how many mods.
pub(super) fn shared_in_words(known: &KnownPackage, around: &Around) -> Option<String>
{
    let comparison = known.comparison.as_ref()?;
    let files = comparison.entries.iter().filter(|entry| return entry.is_conflict()).count();
    let with = match comparison.shared.as_slice()
    {
        [] => return None,
        [(only, _)] => around.name(only).to_string(),
        several => counted(several.len(), "mod", "mods"),
    };
    return Some(format!("shares {} with {with}", counted(files, "file", "files")));
}
