//! The bar at the left that leads to every page. It never moves, whatever page
//! is open.

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, pos2, vec2};
use super::cards::overline;
use super::game_facts::GameFacts;
use super::scan_findings::warnings_of_loader;
use super::icons::Icon;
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

/// The pages that belong together, under the word over them.
const GROUPS: [(&str, &[UiTab]); 3] = [
    ("Mods", &[UiTab::Content, UiTab::Mods, UiTab::Import, UiTab::Loader]),
    ("Play", &[UiTab::Run, UiTab::Saves, UiTab::Completion, UiTab::Map, UiTab::Steam]),
    ("Manage", &[UiTab::Home, UiTab::Health, UiTab::Telemetry, UiTab::Bytes, UiTab::Memory, UiTab::Game]),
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
        egui::SidePanel::left("navigation").frame(frame).resizable(false).exact_width(width).show(context, |ui| {
            egui::ScrollArea::vertical().id_salt("navigation_items").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (index, (group, tabs)) in GROUPS.into_iter().enumerate()
                {
                    if index > 0
                    {
                        ui.add_space(12.0);
                    }
                    if is_wide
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
                        self.navigation_item(ui, tab, facts.loader.as_deref(), is_wide);
                    }
                }
            });
        });
    }

    fn navigation_item(&mut self, ui: &mut egui::Ui, tab: UiTab, loader: Option<&str>, is_wide: bool)
    {
        let (icon, name) = page_look(tab);
        let name = loader.filter(|_| return tab == UiTab::Loader).unwrap_or(name);
        let is_open = self.tab == tab;
        let (cell, response) = ui.allocate_exact_size(vec2(ui.available_width(), ITEM_HEIGHT), egui::Sense::click());
        response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_open, name));
        let colors = colors(ui);
        let is_near = response.hovered() || response.has_focus();
        let (fill, ink, sign) = match (is_open, is_near)
        {
            (true, _) => (colors.chosen, colors.text, colors.accent),
            (false, true) => (colors.hovered, colors.text, colors.text),
            (false, false) => (Color32::TRANSPARENT, colors.muted, colors.muted),
        };
        let painter = ui.painter_at(cell);
        painter.rect_filled(cell, CornerRadius::same(theme::CONTROL_CORNER), fill);
        if is_open
        {
            let mark = Rect::from_center_size(pos2(cell.left() + 1.5, cell.center().y), vec2(3.0, ITEM_HEIGHT * 0.5));
            painter.rect_filled(mark, CornerRadius::same(2), colors.accent);
        }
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
        let response = match (shortcut_of(tab), &badge)
        {
            (Some(keys), _) if is_wide => response.on_hover_text(keys),
            (keys, badge) if !is_wide => response.on_hover_ui(|ui| {
                ui.strong(name);
                if let Some(badge) = badge
                {
                    ui.colored_label(badge.color, &badge.text);
                }
                if let Some(keys) = keys
                {
                    ui.weak(keys);
                }
            }),
            _ => response,
        };
        if response.clicked()
        {
            self.tab = tab;
        }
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
