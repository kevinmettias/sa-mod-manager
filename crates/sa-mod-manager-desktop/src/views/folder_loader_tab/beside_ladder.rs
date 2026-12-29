//! What stands beside the ladder: the folder that is looked at, the files that several
//! folders have with the one that wins them, and what the loader wrote about the last run.

use eframe::egui::{self, Align, Layout, Rect, Sense, Vec2, pos2, vec2};
use super::{LoaderAsk, LoaderLook};
use super::super::cards::fold;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{LongList, counted, fold_card, notice, thousands, titled_card, told, told_line};
use super::super::scan_findings::loader_warnings;
use crate::theme::{self, colors};
use crate::window::Meeting;

const TILE_SIDE: f32 = 44.0;
const SMALL_TILE: f32 = 22.0;
const TILE_GAP: f32 = 4.0;

/// How many meetings, files and mods are shown before somebody asks for all of them.
const FIRST_MEETINGS: usize = 8;
const FIRST_FILES: usize = 12;

const MENU_WIDTH: f32 = 220.0;

pub(super) fn beside_ladder(ui: &mut egui::Ui, look: &LoaderLook<'_>, asks: &mut Vec<LoaderAsk>)
{
    picked_folder(ui, look, asks);
    clashes(ui, look, asks);
    merged(ui, look);
    last_run(ui, look);
    beside_the_loader(ui, look);
}

/// The folder that somebody clicked: what it is, and where it stands.
fn picked_folder(ui: &mut egui::Ui, look: &LoaderLook<'_>, asks: &mut Vec<LoaderAsk>)
{
    let Some(row) = look.picked.and_then(|picked| return look.ladder.row(picked)) else
    {
        return;
    };
    super::super::cards::card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal_top(|ui| {
            let (tile, sign) = ui.allocate_exact_size(Vec2::splat(TILE_SIDE), Sense::hover());
            sign.explained(hints::folder_loader::PICKED.named(&row.name));
            look.paint_tile(ui, tile, &row.folder, 1.0);
            ui.add_space(4.0);
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if icon_button(ui, Icon::Close, &hints::folder_loader::LOOK_AT_ALL).clicked()
                {
                    asks.push(LoaderAsk::Pick(None));
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add(egui::Label::new(theme::strong(ui, row.name.as_str(), theme::SUBTITLE_SIZE)).truncate()).explained(hints::folder_loader::PICKED.named(&row.name));
                    let place = look.ladder.rows.iter().position(|other| return other.folder == row.folder).unwrap_or(0).saturating_add(1);
                    let stand = if row.is_loaded() { format!("Number {}, place {place} of {}", row.priority, look.ladder.loaded()) } else { "Not loaded".to_string() };
                    let stand = format!("{stand}  \u{b7}  {}", row.folder);
                    ui.add(egui::Label::new(theme::muted(ui, stand.as_str())).truncate()).explained(hints::folder_loader::PLACE.now(&stand));
                });
            });
        });
        let kinds: Vec<String> = row.kinds.iter().map(|(kind, count)| return format!("{} {}", kind.short_label(), thousands(*count))).collect();
        let files = counted(row.files, "file", "files");
        told_line(ui, &if kinds.is_empty() { files } else { format!("{files}  \u{b7}  {}", kinds.join(", ")) }).explained(&hints::folder_loader::KINDS);
        ui.horizontal_wrapped(|ui| {
            if labeled_button(ui, Icon::Folder, hints::folder_loader::FILES.name, Weight::Plain).explained(&hints::folder_loader::FILES).clicked()
            {
                asks.push(LoaderAsk::Files(row.name.clone()));
            }
            if labeled_button(ui, Icon::Edit, "Details", Weight::Plain).explained(&hints::folder_loader::DETAILS).clicked()
            {
                asks.push(LoaderAsk::Details(row.mod_id.clone()));
            }
            if row.is_pinned && row.is_loaded()
                && labeled_button(ui, Icon::Undo, "Follow the order", Weight::Plain).explained(&hints::folder_loader::FOLLOW).clicked()
            {
                asks.push(LoaderAsk::FollowOrder(row.folder.clone()));
            }
        });
    });
}

fn is_about(meeting: &Meeting, look: &LoaderLook<'_>) -> bool
{
    return look.picked.is_none_or(|picked| return meeting.has(picked));
}

fn clashes(ui: &mut egui::Ui, look: &LoaderLook<'_>, asks: &mut Vec<LoaderAsk>)
{
    let found: Vec<&Meeting> = look.ladder.clashes.iter().filter(|meeting| return is_about(meeting, look)).collect();
    titled_card(ui, Icon::Sliders, &hints::folder_loader::DECIDE, |ui| {
        if found.is_empty()
        {
            let done = colors(ui).done;
            let text = if look.picked.is_some() { "No other folder has a file of this one, so its number changes nothing." } else { "No two folders have the same file, so their numbers change nothing at the moment." };
            notice(ui, Icon::Check, done, text).explained(&hints::folder_loader::NO_MEETING);
            return;
        }
        told(ui, &format!("Where several folders have the same file, {} takes that of the highest number.", look.loader));
        let list = LongList::new(ui, "loader_clashes", [found.len(), FIRST_MEETINGS]);
        for meeting in found.into_iter().take(list.shown(ui))
        {
            clash(ui, look, meeting, asks);
        }
        list.more_button(ui);
    });
}

/// One group of folders that meet, with the one that wins first.
fn clash(ui: &mut egui::Ui, look: &LoaderLook<'_>, meeting: &Meeting, asks: &mut Vec<LoaderAsk>)
{
    let colors = colors(ui);
    let Some((winner, others)) = meeting.folders.split_first() else
    {
        return;
    };
    let ground = egui::Frame::new().fill(colors.sunken).corner_radius(egui::CornerRadius::same(theme::CONTROL_CORNER)).inner_margin(egui::Margin::symmetric(12, 9));
    ground.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            tiles(ui, look, meeting);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("Change", |ui| {
                    ui.set_min_width(MENU_WIDTH);
                    ui.label(theme::muted(ui, hints::folder_loader::WHICH_WINS.name)).explained(&hints::folder_loader::WHICH_WINS);
                    for folder in &meeting.folders
                    {
                        let is_winner = folder == winner && !meeting.is_tied;
                        let hint = hints::folder_loader::LET_WIN.named(look.name(folder)).now(if is_winner { "It wins already" } else { "" });
                        if ui.selectable_label(is_winner, look.name(folder)).explained(hint).clicked()
                        {
                            asks.push(LoaderAsk::Numbers(look.ladder.won_by(meeting, folder, look.limit)));
                            ui.close_menu();
                        }
                    }
                }).response.explained(&hints::folder_loader::CHANGE_WINNER);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let mut words = egui::text::LayoutJob::default();
                    let mut say = |text: &str, color: egui::Color32, is_strong: bool| {
                        let font = if is_strong { theme::strong_font(ui.style(), theme::BODY_SIZE) } else { egui::FontId::proportional(theme::BODY_SIZE) };
                        words.append(text, 0.0, egui::TextFormat::simple(font, color));
                    };
                    let names: Vec<&str> = others.iter().map(|folder| return look.name(folder)).collect();
                    say(look.name(winner), colors.text, true);
                    if meeting.is_tied
                    {
                        say(" and ", colors.muted, false);
                        say(&names.join(", "), colors.text, true);
                    }
                    else
                    {
                        say(" wins", theme::ink(ui, colors.done), false);
                        say(&format!(" over {}", names.join(", ")), colors.muted, false);
                    }
                    let whole = words.text.clone();
                    ui.add(egui::Label::new(words).truncate()).explained(hints::folder_loader::MEETING.now(whole));
                });
            });
        });
        if meeting.is_tied
        {
            ui.label(egui::RichText::new("They have the same number, so nobody can say which of them wins.").color(theme::ink(ui, colors.warning))).explained(&hints::folder_loader::TIED);
        }
        files_of(ui, meeting);
    });
}

/// The signs of the mods that meet, that of the winner first and the others paler.
fn tiles(ui: &mut egui::Ui, look: &LoaderLook<'_>, meeting: &Meeting)
{
    let folders = &meeting.folders;
    // cast: allow a handful of tiles
    let width = folders.len() as f32 * (SMALL_TILE + TILE_GAP);
    let (area, line) = ui.allocate_exact_size(vec2(width, SMALL_TILE), Sense::hover());
    for (place, folder) in folders.iter().enumerate()
    {
        // cast: allow a handful of tiles
        let left = area.left() + place as f32 * (SMALL_TILE + TILE_GAP);
        let tile = Rect::from_min_size(pos2(left, area.top()), Vec2::splat(SMALL_TILE));
        look.paint_tile(ui, tile, folder, if place == 0 { 1.0 } else { 0.55 });
        let stand = if meeting.is_tied { "" } else if place == 0 { "It wins" } else { "It gives way here" };
        ui.interact(tile, line.id.with(place), Sense::hover()).explained(hints::folder_loader::MEETING.named(look.name(folder)).now(stand));
    }
}

/// The files of a meeting: named where they are few, folded where they are many.
fn files_of(ui: &mut egui::Ui, meeting: &Meeting)
{
    if let [only] = meeting.files.as_slice()
    {
        told_line(ui, only).explained(&hints::folder_loader::SAME_FILE);
        return;
    }
    let title = theme::muted(ui, counted(meeting.files.len(), "file", "files"));
    fold(title).id_salt(&meeting.folders).show(ui, |ui| {
        let list = LongList::new(ui, "files_of_meeting", [meeting.files.len(), FIRST_FILES]);
        ui.spacing_mut().item_spacing.y = 3.0;
        for file in meeting.files.iter().take(list.shown(ui))
        {
            told_line(ui, file).explained(&hints::folder_loader::SAME_FILE);
        }
        list.more_button(ui);
    }).header_response.explained(&hints::folder_loader::SAME_FILES);
}

fn merged(ui: &mut egui::Ui, look: &LoaderLook<'_>)
{
    let found: Vec<&Meeting> = look.ladder.merged.iter().filter(|meeting| return is_about(meeting, look)).collect();
    if found.is_empty()
    {
        return;
    }
    let files: usize = found.iter().map(|meeting| return meeting.files.len()).fold(0, usize::saturating_add);
    let state = format!("{}, no folder loses its own lines", counted(files, "file", "files"));
    fold_card(Icon::Plus, &hints::folder_loader::MERGED, &state).keyed("loader_merged").show(ui, |ui| {
        told(ui, &format!("{} joins these files line by line. The numbers only count where two folders change the same line.", look.loader));
        for meeting in found
        {
            let names: Vec<&str> = meeting.folders.iter().map(|folder| return look.name(folder)).collect();
            ui.add(egui::Label::new(theme::strong(ui, names.join("  +  "), theme::BODY_SIZE)).wrap()).explained(&hints::folder_loader::MERGED_FOLDERS);
            told_line(ui, &meeting.files.join(", ")).explained(&hints::folder_loader::MERGED_FILES);
        }
    });
}

fn last_run(ui: &mut egui::Ui, look: &LoaderLook<'_>)
{
    let Some(log) = look.log else
    {
        return;
    };
    titled_card(ui, Icon::Play, &hints::folder_loader::LAST_RUN, |ui| {
        let name = log.version.as_ref().map_or_else(|| return look.loader.to_string(), |version| return format!("{} {version}", look.loader));
        if super::super::scan_findings::warnings_of_loader(log) == 0
        {
            let done = colors(ui).done;
            notice(ui, Icon::Check, done, &format!("{name} loaded everything without a warning.")).explained(&hints::folder_loader::CLEAN_RUN);
        }
        loader_warnings(ui, log, look.loader);
    });
}

/// The mods that somebody misses in the ladder, and why they are not there.
fn beside_the_loader(ui: &mut egui::Ui, look: &LoaderLook<'_>)
{
    if look.ladder.beside.is_empty() || look.picked.is_some()
    {
        return;
    }
    let state = format!("{} straight into the game's folder", counted(look.ladder.beside.len(), "mod goes", "mods go"));
    let title = format!("Without {}", look.loader);
    fold_card(Icon::Library, hints::folder_loader::BESIDE.named(&title), &state).keyed("beside_loader").show(ui, |ui| {
        told(ui, "No number is asked for these. Where they have the same file, the order of the mods decides.");
        for name in &look.ladder.beside
        {
            ui.label(name).explained(hints::folder_loader::BESIDE_MOD.named(name));
        }
    });
}
