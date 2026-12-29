//! The bar at the left that leads to every page. It never moves, whatever page
//! is open.

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, pos2, vec2};
use super::cards::overline;
use super::game_facts::GameFacts;
use super::hint::{Explained, Hint};
use super::hints;
use super::scan_findings::warnings_of_loader;
use super::icons::Icon;
use super::motion::{GLIDING, gliding};
use super::progress_marks::whole_percent;
use super::super::state::UiTab;
use super::super::theme::{self, colors};
use super::super::window::ManagerWindow;

const WIDE: f32 = 176.0;
const NARROW: f32 = 54.0;
/// A window narrower than this has the icons alone.
const LEAST_FOR_WORDS: f32 = 1200.0;

const ITEM_HEIGHT: f32 = 34.0;
const ICON_SIDE: f32 = 18.0;

/// The pages that belong together, under the word over them. What everybody begins with
/// stands above them all and needs none.
const GROUPS: [(Option<&Hint>, &[UiTab]); 4] = [
    (None, &[UiTab::Home]),
    (Some(&hints::window::GROUP_MODS), &[UiTab::Content, UiTab::Mods, UiTab::Import, UiTab::Loader]),
    (Some(&hints::window::GROUP_PLAY), &[UiTab::Run, UiTab::Saves, UiTab::Completion, UiTab::Map, UiTab::Steam]),
    (Some(&hints::window::GROUP_MANAGE), &[UiTab::Health, UiTab::Telemetry, UiTab::Bytes, UiTab::Memory, UiTab::Game]),
];

/// The icon and the name of a page.
pub(super) fn page_look(tab: UiTab) -> (Icon, &'static str)
{
    return match tab
    {
        UiTab::Home | UiTab::Profiles => (Icon::Overview, "Overview"),
        UiTab::Mods => (Icon::Library, "Library"),
        UiTab::Content => (Icon::Content, "Content"),
        UiTab::Loader => (Icon::Sliders, "Loader"),
        UiTab::Import => (Icon::Import, "Import"),
        UiTab::Run => (Icon::Play, "Play"),
        UiTab::Telemetry => (Icon::Telemetry, "Telemetry"),
        UiTab::Health => (Icon::Health, "Health"),
        UiTab::Saves => (Icon::Saves, "Saves"),
        UiTab::Completion => (Icon::Completion, "Completion"),
        UiTab::Map => (Icon::Map, "Map"),
        UiTab::Steam => (Icon::Award, "Steam"),
        UiTab::Game => (Icon::Game, "Games"),
        UiTab::Bytes => (Icon::Bytes, "Bytes"),
        UiTab::Memory => (Icon::Memory, "Memory"),
    };
}

/// What a page is for.
pub(super) fn page_hint(tab: UiTab) -> &'static Hint
{
    return match tab
    {
        UiTab::Home | UiTab::Profiles => &hints::window::PAGE_OVERVIEW,
        UiTab::Mods => &hints::window::PAGE_LIBRARY,
        UiTab::Content => &hints::window::PAGE_CONTENT,
        UiTab::Loader => &hints::window::PAGE_LOADER,
        UiTab::Import => &hints::window::PAGE_IMPORT,
        UiTab::Run => &hints::window::PAGE_PLAY,
        UiTab::Telemetry => &hints::window::PAGE_TELEMETRY,
        UiTab::Health => &hints::window::PAGE_HEALTH,
        UiTab::Saves => &hints::window::PAGE_SAVES,
        UiTab::Completion => &hints::window::PAGE_COMPLETION,
        UiTab::Map => &hints::window::PAGE_MAP,
        UiTab::Steam => &hints::window::PAGE_STEAM,
        UiTab::Game => &hints::window::PAGE_GAMES,
        UiTab::Bytes => &hints::window::PAGE_BYTES,
        UiTab::Memory => &hints::window::PAGE_MEMORY,
    };
}

/// What stands at the end of a page's line.
struct Badge
{
    text: String,
    color: Color32,
}

impl ManagerWindow
{
    pub(crate) fn navigation(&mut self, context: &egui::Context)
    {
        let is_wide = context.screen_rect().width() >= LEAST_FOR_WORDS;
        let width = if is_wide { WIDE } else { NARROW };
        let fill = theme::Colors::of(&context.style().visuals).surface;
        let frame = egui::Frame::new().fill(fill).inner_margin(Margin::symmetric(8, 10));
        let facts = GameFacts::of(context, &self.inputs.game_root);
        // How far the game is stands beside its page on every page, so the save is read
        // from the beginning.
        let root = self.game_root();
        self.completion.follow(context, &self.save_source, &root);
        egui::SidePanel::left("navigation").frame(frame).resizable(false).exact_width(width).show(context, |ui| {
            egui::ScrollArea::vertical().id_salt("navigation_items").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                // The mark of the open page lies below all of them, and goes from one to the next.
                let [ground, mark] = [0, 1].map(|_| return ui.painter().add(egui::Shape::Noop));
                let top = ui.min_rect().top();
                let mut open = None;
                for (index, (group, tabs)) in GROUPS.into_iter().enumerate()
                {
                    if index > 0
                    {
                        ui.add_space(12.0);
                    }
                    if let Some(group) = group.filter(|_| return is_wide)
                    {
                        ui.horizontal(|ui| {
                            ui.add_space(9.0);
                            overline(ui, group);
                        });
                        ui.add_space(2.0);
                    }
                    else if index > 0
                    {
                        ui.separator();
                    }
                    for tab in tabs.iter().copied().filter(|tab| return *tab != UiTab::Loader || facts.loader.is_some())
                    {
                        open = self.navigation_item(ui, tab, facts.loader.as_deref(), is_wide).or(open);
                    }
                }
                if let Some(cell) = open
                {
                    let at = top + gliding(ui.ctx(), ui.id().with("open_page"), cell.top() - top, GLIDING);
                    let cell = Rect::from_min_size(pos2(cell.left(), at), cell.size());
                    let bar = Rect::from_center_size(pos2(cell.left() + 1.5, cell.center().y), vec2(3.0, ITEM_HEIGHT * 0.5));
                    let colors = colors(ui);
                    ui.painter().set(ground, egui::Shape::rect_filled(cell, CornerRadius::same(theme::CONTROL_CORNER), colors.chosen));
                    ui.painter().set(mark, egui::Shape::rect_filled(bar, CornerRadius::same(2), colors.accent));
                }
            });
        });
    }

    /// One page. Returns where it stands when it is the open one.
    fn navigation_item(&mut self, ui: &mut egui::Ui, tab: UiTab, loader: Option<&str>, is_wide: bool) -> Option<Rect>
    {
        let (icon, name) = page_look(tab);
        let name = loader.filter(|_| return tab == UiTab::Loader).unwrap_or(name);
        let is_open = self.tab == tab;
        let (cell, response) = ui.allocate_exact_size(vec2(ui.available_width(), ITEM_HEIGHT), egui::Sense::click());
        response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_open, name));
        let colors = colors(ui);
        let is_near = response.hovered() || response.has_focus();
        let near = ui.ctx().animate_bool(response.id.with("near"), is_near && !is_open);
        let ink = if is_open { colors.text } else { theme::mixed(colors.muted, colors.text, near) };
        let sign = if is_open { colors.accent } else { ink };
        let painter = ui.painter_at(cell);
        painter.rect_filled(cell, CornerRadius::same(theme::CONTROL_CORNER), colors.hovered.gamma_multiply(near));
        let icon_at = if is_wide { pos2(cell.left() + 20.0, cell.center().y) } else { cell.center() };
        icon.paint(&painter, icon_at, ICON_SIDE, sign);
        let badge = self.badge_of(tab, colors);
        let mut right = cell.right() - 8.0;
        match (&badge, is_wide)
        {
            (Some(badge), true) =>
            {
                let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
                let figure = painter.layout_no_wrap(badge.text.clone(), font, badge.color);
                right -= figure.size().x;
                painter.galley(pos2(right, cell.center().y - figure.size().y / 2.0), figure, badge.color);
                right -= 6.0;
            }
            (Some(badge), false) =>
            {
                let dot: Pos2 = pos2(icon_at.x + ICON_SIDE * 0.55, icon_at.y - ICON_SIDE * 0.5);
                painter.circle_filled(dot, 3.5, badge.color);
            }
            (None, _) =>
            {}
        }
        if is_wide
        {
            let font = if is_open { theme::strong_font(ui.style(), theme::BODY_SIZE) } else { egui::FontId::proportional(theme::BODY_SIZE) };
            let left = cell.left() + 38.0;
            let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), font, ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width((right - left).max(0.0));
            let text = ui.fonts(|fonts| return fonts.layout_job(job));
            painter.galley(pos2(left, cell.center().y - text.size().y / 2.0), text, ink);
        }
        let figure = badge.map(|badge| return badge.text).unwrap_or_default();
        let response = response.explained(page_hint(tab).named(name).now(figure).keyed(shortcut_of(tab).unwrap_or_default()));
        if response.clicked()
        {
            self.tab = tab;
        }
        // Also right after the click: otherwise none would be marked for the blink of an eye.
        return (self.tab == tab).then_some(cell);
    }

    fn badge_of(&self, tab: UiTab, colors: &theme::Colors) -> Option<Badge>
    {
        return match tab
        {
            UiTab::Completion =>
            {
                let checklist = self.completion.checklist.as_ref()?;
                // The figure that the page itself begins with.
                let of_game = checklist.report.game_percent.as_ref().and_then(|percent| return percent.as_f64());
                Some(Badge { text: whole_percent(of_game.unwrap_or(checklist.report.true_percent_by_item)), color: colors.done })
            }
            UiTab::Run if self.is_game_running() => Some(Badge { text: "running".to_string(), color: colors.done }),
            UiTab::Run if !self.pending_runs.is_empty() =>
            {
                Some(Badge { text: self.pending_runs.len().to_string(), color: colors.warning })
            }
            UiTab::Loader if self.loader_log.as_ref().is_some_and(|log| return !log.is_clean()) =>
            {
                let count = self.loader_log.as_ref().map_or(0, warnings_of_loader);
                Some(Badge { text: count.to_string(), color: colors.warning })
            }
            _ => None,
        };
    }
}

/// The keys that open a page, for its hint.
pub(super) fn shortcut_of(tab: UiTab) -> Option<String>
{
    let keys = super::super::window::TAB_KEYS;
    return keys.into_iter().find(|(_, page)| return *page == tab).map(|(key, _)| return format!("Ctrl+{}", key.symbol_or_name()));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn every_page_can_be_reached_and_only_once()
    {
        for tab in UiTab::ALL.into_iter().filter(|tab| return *tab != UiTab::Profiles)
        {
            let places = GROUPS.iter().flat_map(|(_, tabs)| return tabs.iter()).filter(|other| return **other == tab).count();
            assert_eq!(places, 1, "{}", tab.as_key());
            assert!(tab == UiTab::Loader || shortcut_of(tab).is_some(), "no keys open {}", tab.as_key());
        }
    }
}
