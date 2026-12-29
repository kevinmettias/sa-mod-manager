//! The lines of the file tree: folders and mods that open and close, and files
//! with the mod each of them is from. The files of a package that is not in the
//! library yet are listed the same way.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, TextFormat, Vec2, pos2, vec2};
use egui::text::{LayoutJob, TextWrapping};
use std::collections::BTreeMap;
use super::cards::paint_fold_mark;
use super::found_words::with_found;
use super::hint::{Explained, Said};
use super::hints;
use super::icons::{ICON_SIDE, Icon};
use super::mod_tile::paint_mod_tile;
use super::page_parts::{counted, thousands};
use super::scroll_fade::show_faded;
use super::ContentEntry;
use crate::prelude::{file_name, is_winner_pattern_match};
use crate::theme::{self, colors};
use crate::window::{Branch, FileOrder, ListedFiles, TreeRow};

const ROW_HEIGHT: f32 = 28.0;

/// How far each level stands in from the one above it.
const INDENT: f32 = 18.0;

/// Deep levels take no more than this part of the line.
const MOST_INDENT: f32 = 0.4;

/// Where the parts of a line begin, from its own level.
const MARK_AT: f32 = 12.0;
const ICON_AT: f32 = 31.0;
const NAME_AT: f32 = 46.0;

/// The tile of a mod before its name, and the room between several of them.
const TILE_SIDE: f32 = 18.0;
const TILE_GAP: f32 = 4.0;

/// So many mods of a folder are shown by their tiles.
const MOST_TILES: usize = 5;

/// The columns behind the names.
const FIGURE_WIDTH: f32 = 66.0;
const MOD_SHARE: f32 = 0.3;
/// Two mods stand there, where one wins over another.
const SHARED_SHARE: f32 = 0.38;
/// In a list by mods the last column tells the kinds of the files.
const KIND_SHARE: f32 = 0.42;
const LEAST_MOD_WIDTH: f32 = 96.0;
const MOST_MOD_WIDTH: f32 = 340.0;
const COLUMN_GAP: f32 = 14.0;

/// The room at the right for the menu of a line, and for the bar of the list.
const MENU_SIDE: f32 = 24.0;
const BAR_WIDTH: f32 = 10.0;

/// The marks behind the name of a folder: how many of its files are shared, and
/// the priority that its loader gives it.
const SHARED_WIDTH: f32 = 48.0;
const PRIORITY_WIDTH: f32 = 72.0;

/// The menu of a file is as wide as this at least.
const MENU_WIDTH: f32 = 230.0;

/// A rule of the profile for the winner of files: which files, and which mod.
pub(super) type WinnerRule = (String, String);

/// What the lines need beyond the files.
pub(super) struct TreeLook<'a>
{
    pub(super) entries: &'a [ContentEntry],
    /// The names of the mods by their ids.
    pub(super) names: &'a BTreeMap<String, String>,
    pub(super) pictures: &'a BTreeMap<String, egui::TextureId>,
    /// The rules of the profile, which the user made.
    pub(super) rules: &'a [WinnerRule],
    /// The package whose files these are, when it is only looked at: there is
    /// nothing to choose yet, and that all is from it needs no telling.
    pub(super) newcomer: Option<&'a str>,
}

impl TreeLook<'_>
{
    fn name<'text>(&'text self, id: &'text str) -> &'text str
    {
        return name_in(self.names, id);
    }

    /// The other mods that bring the file too.
    fn others(&self, entry: &ContentEntry, id: &str) -> String
    {
        return others_in(self.names, entry, id);
    }

    fn paint_tile(&self, ui: &egui::Ui, area: Rect, id: &str)
    {
        paint_mod_tile(ui, area, [id, self.name(id)], self.pictures.get(id).copied(), 1.0);
    }
}

/// The name of a mod, or its id where it has no name.
fn name_in<'text>(names: &'text BTreeMap<String, String>, id: &'text str) -> &'text str
{
    return names.get(id).map_or(id, String::as_str);
}

/// The mods that bring the file beside the one with this id.
fn others_in(names: &BTreeMap<String, String>, entry: &ContentEntry, id: &str) -> String
{
    let others: Vec<&str> = entry.providers.iter().filter(|other| return other.as_str() != id).map(|other| return name_in(names, other)).collect();
    return others.join(", ");
}

/// What a line asks for.
#[derive(Debug, PartialEq)]
pub(super) enum TreeAsk
{
    Fold { key: String, is_open: bool },
    Details(String),
    /// Let this mod bring the file from now on.
    Winner { target: String, id: String },
    /// Forget the rule, so that the order of the mods decides again.
    ByOrder { pattern: String },
}

/// The list, as wide and as high as the room that is left. What `above` draws
/// scrolls with it.
pub(super) fn tree_list(
    ui: &mut egui::Ui,
    listed: &ListedFiles,
    rows: &[TreeRow<'_>],
    look: &TreeLook<'_>,
    above: impl FnOnce(&mut egui::Ui),
) -> Option<TreeAsk>
{
    let area = egui::ScrollArea::vertical().id_salt("content_files").auto_shrink(false);
    return show_faded(ui, area, |ui| {
        above(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        return tree_lines(ui, listed, rows, look);
    })
    .inner;
}

/// The lines that are in sight, and the room of the others.
fn tree_lines(ui: &mut egui::Ui, listed: &ListedFiles, rows: &[TreeRow<'_>], look: &TreeLook<'_>) -> Option<TreeAsk>
{
    let top = ui.cursor().top();
    // cast: allow: a count of lines, and never below none
    let lines_to = |y: f32| return ((y - top) / ROW_HEIGHT).max(0.0) as usize;
    let first = lines_to(ui.clip_rect().top()).min(rows.len());
    let end = lines_to(ui.clip_rect().bottom()).saturating_add(1).clamp(first, rows.len());
    let mut ask = None;
    ui.add_space(first as f32 * ROW_HEIGHT);
    for row in rows.get(first..end).unwrap_or_default()
    {
        let own = match row
        {
            TreeRow::Branch { branch, depth, is_open, within } =>
            {
                // The folder above has said it, where all is from one mod.
                let tells_mods = look.newcomer.is_none() && (*depth == 0 || within.mods.len() != 1);
                branch_line(ui, listed, &BranchLine { branch, depth: *depth, is_open: *is_open, tells_mods }, look)
            }
            TreeRow::File { place, depth, within, of_mod } =>
            {
                let Some(entry) = look.entries.get(*place) else
                {
                    continue;
                };
                file_line(ui, listed, &FileLine { entry, depth: *depth, within, of_mod: of_mod.or(look.newcomer) }, look)
            }
        };
        ask = own.or(ask.take());
    }
    ui.add_space(rows.len().saturating_sub(end) as f32 * ROW_HEIGHT);
    return ask;
}

/// Where the parts of a line stand.
struct LineRoom
{
    area: Rect,
    /// Where its level begins.
    left: f32,
    name_to: f32,
    /// The right end of the column with counts and kinds.
    figure_to: f32,
    mods: Rect,
}

impl LineRoom
{
    fn of(area: Rect, depth: usize, listed: &ListedFiles, look: &TreeLook<'_>) -> Self
    {
        let has_mods = look.newcomer.is_none() || listed.has_shared();
        let share = match (listed.wish.order, listed.has_shared())
        {
            (FileOrder::Mods, _) => KIND_SHARE,
            (FileOrder::Folders, true) => SHARED_SHARE,
            (FileOrder::Folders, false) => MOD_SHARE,
        };
        let width = area.width();
        let left = area.left() + (depth as f32 * INDENT).min(width * MOST_INDENT);
        let mods_to = area.right() - BAR_WIDTH - MENU_SIDE;
        let mods_from = if has_mods { mods_to - (width * share).clamp(LEAST_MOD_WIDTH, MOST_MOD_WIDTH) } else { mods_to };
        let figure_to = if has_mods { mods_from - COLUMN_GAP } else { mods_to };
        let mods = Rect::from_min_max(pos2(mods_from, area.top()), pos2(mods_to, area.bottom()));
        return Self { area, left, name_to: figure_to - FIGURE_WIDTH, figure_to, mods };
    }

    fn middle(&self) -> f32
    {
        return self.area.center().y;
    }

    /// The ground of a line the pointer is on, and a thin line for each level
    /// above it, that leads up to the folder.
    fn paint_ground(&self, ui: &egui::Ui, depth: usize, is_near: bool)
    {
        let colors = colors(ui);
        if is_near
        {
            let ground = theme::mixed(ui.visuals().panel_fill, colors.hovered, 0.6);
            ui.painter().rect_filled(self.area, CornerRadius::same(theme::CONTROL_CORNER), ground);
        }
        for level in 0..depth
        {
            let x = self.area.left() + level as f32 * INDENT + MARK_AT;
            if x < self.left
            {
                ui.painter().vline(ui.painter().round_to_pixel_center(x), self.area.y_range(), Stroke::new(1.0_f32, colors.line));
            }
        }
    }

    /// The words behind the icon, up to `to`, with what was looked for in colour.
    /// Gives where they end.
    fn paint_name(&self, ui: &egui::Ui, listed: &ListedFiles, parts: &[(&str, FontId, Color32)], to: f32) -> f32
    {
        let from = self.left + NAME_AT;
        let job = with_found(line_of(parts), &listed.wish.search, theme::ink(ui, colors(ui).accent));
        return from + paint_cut(ui, job, pos2(from, self.middle()), to - from);
    }

    /// The name of a folder, behind those of the folders that are told with it.
    /// Where there is no room for all, the first of them go.
    fn paint_folder(&self, ui: &egui::Ui, listed: &ListedFiles, name: &str, to: f32) -> f32
    {
        let colors = colors(ui);
        let (mut above, own) = name.split_at(name.rfind('/').map_or(0, |at| return at.saturating_add(1)));
        let (plain, strong) = (FontId::proportional(theme::BODY_SIZE), theme::strong_font(ui.style(), theme::BODY_SIZE));
        let mut start = "";
        let room = to - self.left - NAME_AT;
        while !above.is_empty() && ui.fonts(|fonts| {
            let line = line_of(&[(start, plain.clone(), colors.muted), (above, plain.clone(), colors.muted), (own, strong.clone(), colors.text)]);
            return fonts.layout_job(line).size().x > room;
        })
        {
            start = "\u{2026}/";
            above = above.split_once('/').map_or("", |(_, rest)| return rest);
        }
        return self.paint_name(ui, listed, &[(start, plain.clone(), colors.muted), (above, plain, colors.muted), (own, strong, colors.text)], to);
    }

    fn paint_figure(&self, ui: &egui::Ui, text: &str, ink: Color32)
    {
        let font = FontId::proportional(theme::SMALL_SIZE);
        ui.painter().text(pos2(self.figure_to, self.middle()), Align2::RIGHT_CENTER, text, font, ink);
    }

    /// Words in the column of the mods, behind the tile of one where it has one.
    fn paint_source(&self, ui: &egui::Ui, tile: Option<&str>, parts: &[(&str, Color32)], look: &TreeLook<'_>)
    {
        let mut from = self.mods.left();
        if let Some(id) = tile
        {
            look.paint_tile(ui, tile_at(from, self.middle()), id);
            from += TILE_SIDE + 8.0;
        }
        let font = FontId::proportional(theme::SMALL_SIZE);
        let parts: Vec<(&str, FontId, Color32)> = parts.iter().map(|(text, ink)| return (*text, font.clone(), *ink)).collect();
        paint_cut(ui, line_of(&parts), pos2(from, self.middle()), self.mods.right() - from);
    }
}

fn tile_at(left: f32, middle: f32) -> Rect
{
    return Rect::from_min_size(pos2(left, middle - TILE_SIDE / 2.0), Vec2::splat(TILE_SIDE));
}

fn line_of(parts: &[(&str, FontId, Color32)]) -> LayoutJob
{
    let mut line = LayoutJob::default();
    for (text, font, ink) in parts
    {
        line.append(text, 0.0, TextFormat::simple(font.clone(), *ink));
    }
    return line;
}

/// Writes one line from `at`, in the middle of its height, and gives its width.
fn paint_cut(ui: &egui::Ui, mut line: LayoutJob, at: egui::Pos2, room: f32) -> f32
{
    line.wrap = TextWrapping::truncate_at_width(room.max(0.0));
    let line = ui.fonts(|fonts| return fonts.layout_job(line));
    let size = line.size();
    ui.painter().galley(pos2(at.x, at.y - size.y / 2.0), line, Color32::PLACEHOLDER);
    return size.x;
}

/// A folder or a mod, and how its line stands.
struct BranchLine<'a>
{
    branch: &'a Branch,
    depth: usize,
    is_open: bool,
    /// Whether it says whose files these are.
    tells_mods: bool,
}

/// A folder or a mod. A click opens or closes it.
fn branch_line(ui: &mut egui::Ui, listed: &ListedFiles, line: &BranchLine<'_>, look: &TreeLook<'_>) -> Option<TreeAsk>
{
    let BranchLine { branch, depth, is_open, tells_mods } = *line;
    let title = if branch.is_mod { look.name(&branch.name) } else { branch.name.as_str() };
    let response = ui.push_id(&branch.key, |ui| return ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click()).1).inner;
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, is_open, title));
    let colors = colors(ui);
    let room = LineRoom::of(response.rect, depth, listed, look);
    let is_near = response.hovered() || response.has_focus();
    room.paint_ground(ui, depth, is_near);
    let openness = ui.ctx().animate_bool_responsive(response.id, is_open);
    paint_fold_mark(ui.painter(), pos2(room.left + MARK_AT, room.middle()), openness, if is_near { colors.text } else { colors.muted });
    let shared = (branch.shared > 0).then(|| return thousands(branch.shared));
    let marks = if shared.is_some() { SHARED_WIDTH } else { 0.0 } + if branch.priority.is_some() { PRIORITY_WIDTH } else { 0.0 };
    let name_to = room.name_to - marks;
    let name_ends = if branch.is_mod
    {
        look.paint_tile(ui, Rect::from_center_size(pos2(room.left + ICON_AT, room.middle()), Vec2::splat(TILE_SIDE)), &branch.name);
        room.paint_name(ui, listed, &[(title, theme::strong_font(ui.style(), theme::BODY_SIZE), colors.text)], name_to)
    }
    else
    {
        Icon::Folder.paint(ui.painter(), pos2(room.left + ICON_AT, room.middle()), 15.0, if is_open { colors.accent } else { colors.muted });
        room.paint_folder(ui, listed, title, name_to)
    };
    if let Some(shared) = &shared
    {
        Icon::Warning.paint(ui.painter(), pos2(name_ends + 17.0, room.middle()), 13.0, colors.warning);
        ui.painter().text(pos2(name_ends + 27.0, room.middle()), Align2::LEFT_CENTER, shared, FontId::proportional(theme::SMALL_SIZE), theme::ink(ui, colors.warning));
    }
    if let Some(priority) = branch.priority
    {
        let from = name_ends + if shared.is_some() { SHARED_WIDTH } else { 0.0 } + 10.0;
        let font = FontId::proportional(theme::TINY_SIZE);
        ui.painter().text(pos2(from, room.middle()), Align2::LEFT_CENTER, format!("priority {priority}"), font, colors.faint);
    }
    room.paint_figure(ui, &counted(branch.count, "file", "files"), colors.muted);
    if listed.wish.order == FileOrder::Folders
    {
        if tells_mods
        {
            paint_mods(ui, &room, branch, look);
        }
    }
    else
    {
        let won = won_of_shared(branch).filter(|_| return branch.is_mod);
        let won_ink = if won == Some(branch.shared) { colors.done } else { colors.warning };
        let won = won.map_or_else(String::new, |won| return format!("Wins {} of {} shared  \u{b7}  ", thousands(won), thousands(branch.shared)));
        let several = branch.kinds.len() > 1;
        // What is all of one kind has its count already.
        let kinds: Vec<String> = branch.kinds.iter().map(|(kind, count)| {
            return if several { format!("{} {}", kind.short_label(), thousands(*count)) } else { kind.short_label() };
        }).collect();
        room.paint_source(ui, None, &[(&won, theme::ink(ui, won_ink)), (&kinds.join("  \u{b7}  "), colors.muted)], look);
    }
    let mut ask = response.clicked().then(|| return TreeAsk::Fold { key: branch.key.clone(), is_open: !is_open });
    response.context_menu(|ui| {
        ui.set_min_width(MENU_WIDTH);
        let fold = if is_open { "Close" } else { "Open" };
        if ui.button(fold).explained(hints::content::OPEN_OR_CLOSE.named(fold)).clicked()
        {
            ask = Some(TreeAsk::Fold { key: branch.key.clone(), is_open: !is_open });
            ui.close_menu();
        }
        let has_details = branch.is_mod && look.newcomer != Some(branch.name.as_str());
        if has_details && ui.button("Details of the mod\u{2026}").explained(&hints::content::MOD_DETAILS).clicked()
        {
            ask = Some(TreeAsk::Details(branch.name.clone()));
            ui.close_menu();
        }
        if !branch.is_mod
        {
            copy_button(ui, &branch.path);
        }
    });
    response.explained(branch_said(branch, look));
    return ask;
}

/// The mods with files in a folder: one with its name, several by their tiles.
fn paint_mods(ui: &egui::Ui, room: &LineRoom, branch: &Branch, look: &TreeLook<'_>)
{
    let ink = colors(ui).muted;
    if let [(only, _)] = branch.mods.as_slice()
    {
        room.paint_source(ui, Some(only), &[(look.name(only), ink)], look);
        return;
    }
    let mut from = room.mods.left();
    for (id, _) in branch.mods.iter().take(MOST_TILES)
    {
        look.paint_tile(ui, tile_at(from, room.middle()), id);
        from += TILE_SIDE + TILE_GAP;
    }
    let more = branch.mods.len().saturating_sub(MOST_TILES);
    let words = if more > 0 { format!("+{more}") } else { counted(branch.mods.len(), "mod", "mods") };
    let font = FontId::proportional(theme::SMALL_SIZE);
    paint_cut(ui, line_of(&[(&words, font, ink)]), pos2(from + 4.0, room.middle()), room.mods.right() - from - 4.0);
}

/// How many of the files that it shares with others a mod wins.
fn won_of_shared(branch: &Branch) -> Option<usize>
{
    let won = branch.mods.iter().find(|(id, _)| return *id == branch.name).map_or(0, |(_, won)| return *won);
    // Those it brings alone are its own in any case.
    let alone = branch.count.saturating_sub(branch.shared);
    return (branch.shared > 0).then(|| return won.saturating_sub(alone));
}

/// What is said about a folder or a mod: how many files it has, how many of them are
/// shared, and whose copies are used.
fn branch_said<'a>(branch: &'a Branch, look: &'a TreeLook<'_>) -> Said<'a>
{
    let shared = if branch.shared > 0 { format!(", {} of them in more than one mod", thousands(branch.shared)) } else { String::new() };
    let mut now = vec![format!("{}{shared}", counted(branch.count, "file", "files"))];
    if let Some(priority) = branch.priority
    {
        now.push(format!("Priority {priority} in the loader, where the higher number wins"));
    }
    if branch.is_mod
    {
        now.extend(won_of_shared(branch).map(|won| return format!("Of the shared ones it wins {}", thousands(won))));
        return hints::content::MOD_IN_LIST.named(look.name(&branch.name)).now(now.join("\n"));
    }
    let used = branch.mods.iter().take(MOST_TILES.saturating_mul(2));
    now.extend(used.map(|(id, count)| return format!("{} from {}", counted(*count, "file", "files"), look.name(id))));
    let hint = if look.newcomer.is_some() { &hints::import::BROUGHT_FOLDER } else { &hints::content::FOLDER };
    return hint.named(branch.path.as_str()).now(now.join("\n"));
}

/// A file, and what its line needs to know about where it stands.
struct FileLine<'a>
{
    entry: &'a ContentEntry,
    depth: usize,
    within: &'a Branch,
    /// The mod whose files these are, in a list by mods.
    of_mod: Option<&'a str>,
}

fn file_line(ui: &mut egui::Ui, listed: &ListedFiles, line: &FileLine<'_>, look: &TreeLook<'_>) -> Option<TreeAsk>
{
    let entry = line.entry;
    let colors = colors(ui);
    let salt = (line.of_mod, &entry.target);
    let (response, menu) = ui
        .push_id(salt, |ui| {
            let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
            let place = Rect::from_center_size(pos2(area.right() - BAR_WIDTH - MENU_SIDE / 2.0, area.center().y), Vec2::splat(MENU_SIDE));
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(place).id_salt("menu"));
            let button = egui::Button::new("").frame(false).min_size(place.size());
            // Behind the line itself, so that it stays lit while its menu is open.
            let mut ask = None;
            let menu = egui::menu::menu_custom_button(&mut side, button, |ui| ask = file_menu(ui, entry, look)).response;
            return (response, (menu, ask));
        })
        .inner;
    let (menu, mut ask) = menu;
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &entry.target));
    let room = LineRoom::of(response.rect, line.depth, listed, look);
    let is_near = response.contains_pointer() || response.has_focus() || menu.has_focus();
    room.paint_ground(ui, line.depth, is_near);
    let winner = entry.deployed_winner();
    let is_lost = line.of_mod.is_some_and(|id| return winner != Some(id));
    let (icon, icon_ink) = match (entry.is_conflict(), winner)
    {
        (true, None) => (Icon::Warning, colors.danger),
        (true, Some(_)) => (Icon::Warning, colors.warning),
        (false, _) => (Icon::File, colors.faint),
    };
    icon.paint(ui.painter(), pos2(room.left + ICON_AT, room.middle()), 14.0, icon_ink);
    let ink = if is_lost { colors.faint } else { colors.text };
    let has_kind = line.within.has_kinds && listed.wish.category.is_none();
    if has_kind
    {
        room.paint_figure(ui, &entry.category.short_label(), colors.faint);
    }
    // A name takes the columns that have nothing to say about it.
    let name_to = match (has_kind, paint_file_source(ui, &room, line, look))
    {
        (true, _) => room.name_to,
        (false, true) => room.figure_to,
        (false, false) => room.mods.right(),
    };
    room.paint_name(ui, listed, &[(file_name(&entry.target), FontId::proportional(theme::BODY_SIZE), ink)], name_to);
    if is_near || entry.is_conflict()
    {
        let ink = if menu.hovered() || menu.has_focus() { colors.text } else if is_near { colors.muted } else { colors.faint };
        Icon::More.paint(ui.painter(), menu.rect.center(), ICON_SIDE, ink);
    }
    let in_menu = match (entry.is_conflict(), look.newcomer.is_some())
    {
        (true, false) => "Several mods bring this file, and the menu shows which one wins",
        (true, true) => "The winner can be chosen on the Content page, once the package is imported and on",
        (false, _) => "",
    };
    menu.explained(hints::content::FILE_MENU.now(in_menu));
    response.context_menu(|ui| ask = file_menu(ui, entry, look).or(ask.take()));
    response.explained(line_said(entry, look));
    return ask;
}

/// Which mod the file is from. Where all files of a folder are from one mod, the
/// line of the folder says so, and the files do not repeat it. Tells whether it said something.
fn paint_file_source(ui: &egui::Ui, room: &LineRoom, line: &FileLine<'_>, look: &TreeLook<'_>) -> bool
{
    let entry = line.entry;
    let colors = colors(ui);
    let Some(winner) = entry.deployed_winner() else
    {
        room.paint_source(ui, None, &[("No copy is used", theme::ink(ui, colors.danger))], look);
        return true;
    };
    let name = look.name(winner);
    match (line.of_mod, entry.is_conflict())
    {
        (Some(_), false) => return false,
        (Some(id), true) if id == winner =>
        {
            let others = look.others(entry, winner);
            room.paint_source(ui, None, &[("Wins", theme::ink(ui, colors.done)), (" over ", colors.faint), (&others, colors.muted)], look);
        }
        (Some(_), true) => room.paint_source(ui, Some(winner), &[(name, colors.text), (" wins", theme::ink(ui, colors.warning))], look),
        (None, true) =>
        {
            let others = look.others(entry, winner);
            room.paint_source(ui, Some(winner), &[(name, colors.text), (" over ", colors.faint), (&others, colors.muted)], look);
        }
        (None, false) if line.within.mods.len() != 1 => room.paint_source(ui, Some(winner), &[(name, colors.muted)], look),
        (None, false) => return false,
    }
    return true;
}

/// What is said about a file of the profile, under its path in the game.
pub(super) fn file_said<'a>(entry: &'a ContentEntry, names: &BTreeMap<String, String>) -> Said<'a>
{
    let hint = match (entry.is_conflict(), entry.deployed_winner())
    {
        (false, _) => &hints::content::FILE,
        (true, Some(_)) => &hints::content::SHARED_FILE,
        (true, None) => &hints::content::UNDECIDED_FILE,
    };
    return hint.named(entry.target.as_str()).now(told_source(entry, names));
}

/// The same for a line of the list, which knows the rules of the profile, and the
/// package that is only looked at.
fn line_said<'a>(entry: &'a ContentEntry, look: &TreeLook<'_>) -> Said<'a>
{
    if look.newcomer.is_some()
    {
        let hint = if entry.is_conflict() { &hints::import::BROUGHT_SHARED } else { &hints::import::BROUGHT_FILE };
        return hint.named(entry.target.as_str()).now(told_source(entry, look.names));
    }
    let said = file_said(entry, look.names);
    if !entry.is_conflict() || entry.deployed_winner().is_none()
    {
        return said;
    }
    return match rule_of(entry, look.rules)
    {
        Some(((pattern, _), false)) => said.now(format!("{}\nThe rule \u{201c}{pattern}\u{201d} of this profile decides it", told_source(entry, look.names))),
        Some((_, true)) => said.now(format!("{}\nA rule of this profile for this file decides it", told_source(entry, look.names))),
        None => said,
    };
}

/// In words: of which kind the file is, where it is from, and which copy is used.
pub(super) fn told_source(entry: &ContentEntry, names: &BTreeMap<String, String>) -> String
{
    let kind = entry.category.label();
    let Some(winner) = entry.deployed_winner() else
    {
        return format!("{kind}  \u{b7}  Several rules name another mod each, so none of these copies is used: {}", others_in(names, entry, ""));
    };
    if !entry.is_conflict()
    {
        return format!("{kind}  \u{b7}  From {}", name_in(names, winner));
    }
    return format!("{kind}  \u{b7}  {} wins over {}", name_in(names, winner), others_in(names, entry, winner));
}

/// The rule that decides a file, and whether it is about this file alone.
fn rule_of<'a>(entry: &ContentEntry, rules: &'a [WinnerRule]) -> Option<(&'a WinnerRule, bool)>
{
    let is_own = |pattern: &str| return pattern.replace('\\', "/").eq_ignore_ascii_case(&entry.target);
    let matching = || return rules.iter().filter(|(pattern, _)| return is_winner_pattern_match(pattern, &entry.target));
    // One for several files stays the user's to change: a second rule beside it
    // could leave the file without a winner.
    let wide = matching().find(|(pattern, _)| return !is_own(pattern));
    return wide.map(|rule| return (rule, false)).or_else(|| return matching().next().map(|rule| return (rule, true)));
}

/// What can be done with a file: choose its winner, where several mods bring it.
fn file_menu(ui: &mut egui::Ui, entry: &ContentEntry, look: &TreeLook<'_>) -> Option<TreeAsk>
{
    let mut ask = None;
    ui.set_min_width(MENU_WIDTH);
    if entry.is_conflict() && look.newcomer.is_none()
    {
        let rule = rule_of(entry, look.rules);
        ui.label(theme::muted(ui, "Which mod wins this file")).explained(&hints::content::WHO_WINS);
        let can_choose = rule.is_none_or(|(_, is_own)| return is_own);
        for id in entry.providers.iter().rev()
        {
            let is_winner = entry.deployed_winner() == Some(id);
            let said = hints::content::LET_WIN.named(look.name(id)).now(if is_winner { "This mod wins the file now" } else { "" });
            let said = said.refused(if can_choose { "" } else { "A rule for several files decides it" });
            let choice = ui.add_enabled(can_choose, egui::SelectableLabel::new(is_winner, look.name(id)));
            if choice.explained(said).clicked()
            {
                ask = (!is_winner).then(|| return TreeAsk::Winner { target: entry.target.clone(), id: id.clone() });
                ui.close_menu();
            }
        }
        match rule
        {
            Some(((pattern, _), true)) =>
            {
                if ui.button("Go by the order of the mods again").explained(&hints::content::BY_ORDER).clicked()
                {
                    ask = Some(TreeAsk::ByOrder { pattern: pattern.clone() });
                    ui.close_menu();
                }
            }
            Some(((pattern, _), false)) =>
            {
                let told = format!("The rule \u{201c}{pattern}\u{201d} of this profile decides it.\nThe Play page has these rules.");
                ui.label(theme::muted(ui, told)).explained(&hints::content::WIDE_RULE);
            }
            None =>
            {}
        }
        ui.separator();
    }
    let brought: Vec<&String> = entry.providers.iter().filter(|id| return look.newcomer != Some(id.as_str())).collect();
    for id in brought
    {
        let said = hints::content::MOD_DETAILS.named(format!("Details of {}", look.name(id)));
        if ui.button(format!("Details of {}\u{2026}", look.name(id))).explained(said).clicked()
        {
            ask = Some(TreeAsk::Details(id.clone()));
            ui.close_menu();
        }
    }
    copy_button(ui, &entry.target);
    return ask;
}

fn copy_button(ui: &mut egui::Ui, path: &str)
{
    if ui.button("Copy the path").explained(hints::content::COPY_TARGET.now(path)).clicked()
    {
        ui.ctx().copy_text(path.to_string());
        ui.close_menu();
    }
}

#[cfg(test)]
mod tests;
