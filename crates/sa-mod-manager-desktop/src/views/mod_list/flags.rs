//! What is to be known about a mod beside its name: whether its files win or
//! lose against those of others, whether it fits the game, and what is newer.

use eframe::egui::{self, Color32, CornerRadius, pos2, vec2};
use super::super::super::window::UiUpdateBadge;
use super::super::chips::{badge, badge_width};
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::Icon;
use super::super::page_parts::counted;
use super::{BTreeMap, GameCompatEvaluation, GameCompatStatus, ModContentFlags, ModOverwriteState};
use crate::model::ContentCategory;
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

/// One sign: an icon, a number where there is one, and what it means here.
struct Flag
{
    icon: Icon,
    figure: String,
    color: Color32,
    hint: &'static Hint,
    now: String,
}

impl Flag
{
    fn new(icon: Icon, figure: impl Into<String>, color: Color32, hint: &'static Hint) -> Self
    {
        return Self { icon, figure: figure.into(), color, hint, now: String::new() };
    }

    /// With what it says about this one mod.
    fn now(mut self, now: impl Into<String>) -> Self
    {
        self.now = now.into();
        return self;
    }

    fn show(self, ui: &mut egui::Ui)
    {
        let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
        let galley = ui.painter().layout_no_wrap(self.figure, font, self.color);
        let figure_room = if galley.size().x > 0.0 { galley.size().x + 3.0 } else { 0.0 };
        let size = vec2(FLAG_ICON + figure_room + 10.0, FLAG_HEIGHT);
        let (cell, response) = ui.allocate_exact_size(size, egui::Sense::hover());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{}. {}", self.hint.name, self.now)));
        let ground = theme::mixed(colors(ui).surface, self.color, 0.16);
        ui.painter().rect_filled(cell, CornerRadius::same(5), ground);
        let icon_at = pos2(cell.left() + 5.0 + FLAG_ICON / 2.0, cell.center().y);
        self.icon.paint(ui.painter(), icon_at, FLAG_ICON, self.color);
        let text_at = pos2(cell.left() + 8.0 + FLAG_ICON, cell.center().y - galley.size().y / 2.0);
        ui.painter().galley(text_at, galley, self.color);
        response.explained(self.hint.now(self.now));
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
            flags.push(Flag::new(Icon::Warning, "", colors.danger, &hints::mods::NOT_FOR_THIS_GAME).now(&evaluation.reason));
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
                    flags.push(Flag::new(Icon::ChevronDown, "", colors.warning, &hints::mods::LOSES));
                }
                if content.is_some_and(|flags| return flags.overwrites_others)
                {
                    flags.push(Flag::new(Icon::ChevronUp, "", colors.done, &hints::mods::WINS));
                }
            }
        }
        return flags;
    }

    /// The kinds of content the mod brings, as many of them as fit. Each has the same short
    /// name in every row, so that the rows can be compared.
    pub(super) fn show_kinds(&self, ui: &mut egui::Ui, mod_id: &str)
    {
        let Some(flags) = self.content.and_then(|map| return map.get(mod_id)) else
        {
            return;
        };
        let quiet = colors(ui).muted;
        let kinds = telling_kinds(flags);
        let names: Vec<String> = kinds.iter().map(|(category, _)| return category.short_label()).collect();
        let gap = ui.spacing().item_spacing.x;
        let count = names_that_fit(&names, ui.available_width(), |text| return badge_width(ui, text) + gap);
        let (named, rest) = kinds.split_at(count);
        if !rest.is_empty()
        {
            let unnamed: Vec<String> = rest.iter().map(|(category, files)| return format!("{}: {}", category.label(), files_in_words(*files))).collect();
            badge(ui, &format!("+{}", rest.len()), quiet).explained(hints::mods::MORE_KINDS.now(unnamed.join("\n")));
        }
        // From right to left, so the first kind ends up at the left.
        for ((category, files), name) in named.iter().zip(&names).rev()
        {
            badge(ui, name, quiet).explained(hints::mods::KIND.named(category.label()).now(files_in_words(*files)));
        }
    }
}

/// The kinds that say something about a mod, the one with most files first.
fn telling_kinds(flags: &ModContentFlags) -> Vec<&(ContentCategory, usize)>
{
    return flags.kinds.iter().filter(|(category, _)| return !category.is_remainder()).collect();
}

/// How many of the kinds of a mod can be named in `room`. What is left is only counted, and
/// the sign with that number needs room as well.
fn names_that_fit(names: &[String], room: f32, width: impl Fn(&str) -> f32) -> usize
{
    let is_fitting = |count: usize| {
        let rest = names.len().saturating_sub(count);
        let sign = if rest > 0 { width(&format!("+{rest}")) } else { 0.0 };
        let named: f32 = names.iter().take(count).map(|name| return width(name)).sum();
        return named + sign <= room;
    };
    return (0..=names.len().min(MOST_KINDS)).rev().find(|count| return is_fitting(*count)).unwrap_or(0);
}

fn files_in_words(files: usize) -> String
{
    return counted(files, "file", "files");
}

fn update_flags(colors: &theme::Colors, update: &UiUpdateBadge) -> Vec<Flag>
{
    let mut flags = Vec::new();
    if update.own
    {
        let latest = update.latest.as_ref().map(|latest| return format!("Version {latest} is out")).unwrap_or_default();
        flags.push(Flag::new(Icon::Reload, "", colors.accent, &hints::mods::NEWER_VERSION).now(latest));
    }
    if !update.dependencies.is_empty()
    {
        let figure = update.dependencies.len().to_string();
        flags.push(Flag::new(Icon::Reload, figure, colors.warning, &hints::mods::NEEDED_NEWER).now(update.dependencies.join(", ")));
    }
    return flags;
}

fn overwrite_flags(colors: &theme::Colors, state: &ModOverwriteState) -> Vec<Flag>
{
    let mut flags = Vec::new();
    if state.overwritten
    {
        let (color, extent) = if state.full { (colors.danger, "all it brings") } else { (colors.warning, "a part of what it brings") };
        let now = format!("Others replace {}, {extent}", counted(state.losses, "file", "files"));
        flags.push(Flag::new(Icon::ChevronDown, state.losses.to_string(), color, &hints::mods::LOSES).now(now));
    }
    if state.overwrites_others
    {
        let now = format!("It replaces {} of others", counted(state.wins, "file", "files"));
        flags.push(Flag::new(Icon::ChevronUp, state.wins.to_string(), colors.done, &hints::mods::WINS).now(now));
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

    #[test]
    fn a_row_names_as_many_kinds_as_fit_and_counts_the_rest()
    {
        let names = |list: [&str; 4]| return list.map(str::to_string);
        let short = names(["Shaders", "Animation", "Texts", "Notes"]);
        // Every letter is one wide, so the sign "+1" takes two.
        let fitting = |room: f32| return names_that_fit(&short, room, |text| return text.chars().count() as f32);
        assert_eq!(fitting(45.0), MOST_KINDS);
        assert_eq!(fitting(20.0), 2);
        assert_eq!(fitting(3.0), 0, "then only their number");
    }
}
