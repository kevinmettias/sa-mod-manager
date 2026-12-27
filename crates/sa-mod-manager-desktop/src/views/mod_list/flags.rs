//! What is to be known about a mod beside its name: whether its files win or
//! lose against those of others, whether it fits the game, and what is newer.

use eframe::egui::{self, Color32, CornerRadius, pos2, vec2};
use super::super::super::window::UiUpdateBadge;
use super::super::chips::badge;
use super::super::icons::Icon;
use super::{BTreeMap, GameCompatEvaluation, GameCompatStatus, ModContentFlags, ModOverwriteState};
use crate::theme::{self, colors};

/// How many kinds of content a row names before it only counts them.
const MOST_KINDS: usize = 3;

const FLAG_HEIGHT: f32 = 20.0;
const FLAG_ICON: f32 = 11.0;

/// What the last scan and the last check for updates found, by mod.
#[derive(Clone, Copy)]
pub(super) struct FlagSources<'a>
{
    pub(super) overwrite: Option<&'a BTreeMap<String, ModOverwriteState>>,
    pub(super) content: Option<&'a BTreeMap<String, ModContentFlags>>,
    pub(super) compatibility: Option<&'a BTreeMap<String, GameCompatEvaluation>>,
    pub(super) updates: Option<&'a BTreeMap<String, UiUpdateBadge>>,
}

/// One sign: an icon, a number where there is one, and what it means.
struct Flag
{
    icon: Icon,
    figure: String,
    color: Color32,
    hint: String,
}

impl Flag
{
    fn new(icon: Icon, figure: impl Into<String>, color: Color32, hint: impl Into<String>) -> Self
    {
        return Self { icon, figure: figure.into(), color, hint: hint.into() };
    }

    fn show(self, ui: &mut egui::Ui)
    {
        let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
        let galley = ui.painter().layout_no_wrap(self.figure, font, self.color);
        let figure_room = if galley.size().x > 0.0 { galley.size().x + 3.0 } else { 0.0 };
        let size = vec2(FLAG_ICON + figure_room + 10.0, FLAG_HEIGHT);
        let (cell, response) = ui.allocate_exact_size(size, egui::Sense::hover());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &self.hint));
        let ground = theme::mixed(colors(ui).surface, self.color, 0.16);
        ui.painter().rect_filled(cell, CornerRadius::same(5), ground);
        let icon_at = pos2(cell.left() + 5.0 + FLAG_ICON / 2.0, cell.center().y);
        self.icon.paint(ui.painter(), icon_at, FLAG_ICON, self.color);
        let text_at = pos2(cell.left() + 8.0 + FLAG_ICON, cell.center().y - galley.size().y / 2.0);
        ui.painter().galley(text_at, galley, self.color);
        response.on_hover_text(self.hint);
    }
}

impl FlagSources<'_>
{
    /// The signs of one mod, the most pressing first. `ui` runs from right to
    /// left, so that one stands nearest to the edge.
    pub(super) fn show(&self, ui: &mut egui::Ui, mod_id: &str)
    {
        for flag in self.of(colors(ui), mod_id)
        {
            flag.show(ui);
        }
    }

    fn of(&self, colors: &theme::Colors, mod_id: &str) -> Vec<Flag>
    {
        let mut flags = Vec::new();
        if let Some(evaluation) = self.compatibility.and_then(|map| return map.get(mod_id))
            && evaluation.status == GameCompatStatus::ExplicitIncompatible
        {
            let hint = format!("Does not fit the installed game: {}", evaluation.reason);
            flags.push(Flag::new(Icon::Warning, "", colors.danger, hint));
        }
        if let Some(update) = self.updates.and_then(|map| return map.get(mod_id))
        {
            flags.extend(update_flags(colors, update));
        }
        let content = self.content.and_then(|map| return map.get(mod_id));
        match self.overwrite.and_then(|map| return map.get(mod_id))
        {
            Some(state) => flags.extend(overwrite_flags(colors, state)),
            // Only the scan is there, which counts no files.
            None =>
            {
                if content.is_some_and(|flags| return flags.overwritten)
                {
                    flags.push(Flag::new(Icon::ChevronDown, "", colors.warning, "Mods further down replace some of its files"));
                }
                if content.is_some_and(|flags| return flags.overwrites_others)
                {
                    flags.push(Flag::new(Icon::ChevronUp, "", colors.done, "Replaces files of mods above it"));
                }
            }
        }
        return flags;
    }

    /// The kinds of content the mod brings: by their names where there is room,
    /// else by short signs.
    pub(super) fn show_kinds(&self, ui: &mut egui::Ui, mod_id: &str, has_room: bool)
    {
        let Some(flags) = self.content.and_then(|map| return map.get(mod_id)) else
        {
            return;
        };
        let quiet = colors(ui).muted;
        let more = flags.categories.len().saturating_sub(MOST_KINDS);
        if more > 0
        {
            let rest: Vec<String> = flags.categories.iter().skip(MOST_KINDS).map(|category| return category.label()).collect();
            badge(ui, &format!("+{more}"), quiet).on_hover_text(rest.join("\n"));
        }
        // From right to left, so the first kind ends up at the left.
        let named: Vec<_> = flags.categories.iter().take(MOST_KINDS).collect();
        for category in named.into_iter().rev()
        {
            let name = if has_room { category.label() } else { category.short_label() };
            badge(ui, &name, quiet).on_hover_text(category.label());
        }
    }
}

fn update_flags(colors: &theme::Colors, update: &UiUpdateBadge) -> Vec<Flag>
{
    let mut flags = Vec::new();
    if update.own
    {
        let latest = update.latest.as_ref().map(|latest| return format!(": {latest}")).unwrap_or_default();
        flags.push(Flag::new(Icon::Reload, "", colors.accent, format!("There is a newer version{latest}")));
    }
    if !update.dependencies.is_empty()
    {
        let hint = format!("Something it needs has a newer version: {}", update.dependencies.join(", "));
        flags.push(Flag::new(Icon::Reload, update.dependencies.len().to_string(), colors.warning, hint));
    }
    return flags;
}

fn overwrite_flags(colors: &theme::Colors, state: &ModOverwriteState) -> Vec<Flag>
{
    let mut flags = Vec::new();
    if state.overwritten
    {
        let (color, extent) = if state.full { (colors.danger, "all it brings") } else { (colors.warning, "a part of what it brings") };
        let hint = format!("Mods further down replace {} of its files, {extent}", state.losses);
        flags.push(Flag::new(Icon::ChevronDown, state.losses.to_string(), color, hint));
    }
    if state.overwrites_others
    {
        let hint = format!("Replaces {} files of mods above it", state.wins);
        flags.push(Flag::new(Icon::ChevronUp, state.wins.to_string(), colors.done, hint));
    }
    return flags;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_mod_that_loses_everything_says_so_before_what_it_wins()
    {
        let state = ModOverwriteState { wins: 2, losses: 5, overwrites_others: true, overwritten: true, full: true, ..Default::default() };
        let overwrite = BTreeMap::from([("a".to_string(), state)]);
        let sources = FlagSources { overwrite: Some(&overwrite), content: None, compatibility: None, updates: None };
        let colors = theme::Colors::of(&egui::Visuals::dark());
        let told: Vec<(String, Color32)> = sources.of(colors, "a").into_iter().map(|flag| return (flag.figure, flag.color)).collect();
        assert_eq!(told, [("5".to_string(), colors.danger), ("2".to_string(), colors.done)]);
        assert!(sources.of(colors, "b").is_empty(), "a mod nothing is known about has no signs");
    }
}
