//! What can be looked at before a launch: whether something stands in the way, and what the
//! run would put into the game.

use eframe::egui::{self, CornerRadius, FontId, Rect, Sense, Vec2, pos2, vec2};
use crate::views::switch::switch_line;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::mod_tile::{cut, paint_mod_tile};
use super::super::page_parts::{Figure, LongList, counted, figure_tiles, notice, thousands, titled_card, told};
use super::super::progress_marks::paint_bar;
use super::human_bytes;
use crate::prelude::{PreflightOutcome, RunPlan};
use crate::theme::{self, colors};

/// How many mods and warnings are shown before somebody asks for all of them.
const FIRST_MODS: usize = 6;
const FIRST_WARNINGS: usize = 4;

const LINE_HEIGHT: f32 = 36.0;
const TILE_SIDE: f32 = 26.0;
const SIZE_WIDTH: f32 = 150.0;
const BAR_HEIGHT: f32 = 4.0;

/// What one mod puts into the game.
#[derive(Debug, PartialEq, Eq)]
struct Brought
{
    mod_id: String,
    files: usize,
    bytes: u64,
}

/// What each mod brings with all its folders, the largest first.
fn brought_by_mod(plan: &RunPlan) -> Vec<Brought>
{
    let mut each: Vec<Brought> = Vec::new();
    for root in &plan.roots
    {
        match each.iter_mut().find(|brought| return brought.mod_id == root.mod_id)
        {
            Some(brought) =>
            {
                brought.files = brought.files.saturating_add(root.files);
                brought.bytes = brought.bytes.saturating_add(root.bytes);
            }
            None => each.push(Brought { mod_id: root.mod_id.clone(), files: root.files, bytes: root.bytes }),
        }
    }
    each.sort_by_key(|brought| return std::cmp::Reverse((brought.bytes, brought.files)));
    return each;
}

/// What does not get into the game, and why, a sentence each.
fn left_out(plan: &RunPlan) -> Vec<String>
{
    let several = |count: usize, one: &str, many: &str| return (count > 0).then(|| return counted(count, one, many));
    return [
        several(plan.files.skipped, "file is skipped in this profile", "files are skipped in this profile"),
        several(plan.files.suppressed, "file gives way to another mod's", "files give way to another mod's"),
        several(plan.files.already_present, "file is in the game folder already", "files are in the game folder already"),
        several(plan.option_choices.len(), "mod has options that were chosen at its import", "mods have options that were chosen at their import"),
    ]
    .into_iter()
    .flatten()
    .collect();
}

fn check_result(ui: &mut egui::Ui, outcome: &PreflightOutcome, profile: &str)
{
    let colors = colors(ui);
    if outcome.blockers.is_empty()
    {
        let warnings = if outcome.warnings.is_empty() { String::new() } else { format!(", with {}", counted(outcome.warnings.len(), "warning", "warnings")) };
        notice(ui, Icon::Check, colors.done, &format!("Nothing stands in the way of {profile}{warnings}.")).explained(&hints::launch::CHECK_CLEAR);
    }
    for blocker in &outcome.blockers
    {
        notice(ui, Icon::Warning, colors.danger, blocker).explained(&hints::launch::CHECK_BLOCKER);
    }
    let list = LongList::new(ui, "preflight-warnings", [outcome.warnings.len(), FIRST_WARNINGS]);
    for warning in outcome.warnings.iter().take(list.shown(ui))
    {
        ui.horizontal_top(|ui| {
            Icon::Warning.show(ui, 16.0, colors.warning).explained(&hints::launch::CHECK_WARNING);
            ui.add(egui::Label::new(egui::RichText::new(warning).size(theme::SMALL_SIZE)).wrap()).explained(&hints::launch::CHECK_WARNING);
        });
    }
    list.more_button(ui);
}

impl ManagerWindow
{
    /// Only a loader with folder priorities has a profile to put in use.
    pub(super) fn before_play(&mut self, ui: &mut egui::Ui, has_loader: bool)
    {
        titled_card(ui, Icon::Check, &hints::launch::BEFORE_PLAY, |ui| {
            told(ui, "Both only look and tell. Play checks again by itself and stops when something is in the way.");
            ui.horizontal(|ui| {
                if labeled_button(ui, Icon::Check, "Check for problems", Weight::Plain)
                    .explained(&hints::launch::CHECK_PROBLEMS)
                    .clicked()
                {
                    self.check_preflight();
                }
                if labeled_button(ui, Icon::Eye, "Preview changes", Weight::Plain).explained(&hints::launch::PREVIEW_CHANGES).clicked()
                {
                    self.preview_run_plan();
                }
            });
            if let Some(outcome) = &self.summaries.preflight
            {
                check_result(ui, outcome, &self.profile_label(&self.selected_profile));
            }
            // Out of its place while it is drawn, as the lines need the pictures of the window.
            if let Some(plan) = self.summaries.run_plan.take()
            {
                self.planned_run(ui, &plan);
                self.summaries.run_plan = Some(plan);
            }
            if has_loader
            {
                let categories = self.content_categories();
                let loader = categories.loader_folders().label();
                let title = format!("Let {loader} use this profile for the launch");
                switch_line(ui, &mut self.profile_panel.activate, &title).explained(hints::launch::LOADER_PROFILE.named(&title));
            }
            switch_line(ui, &mut self.force_preflight, "Play even when a check stands in the way").explained(&hints::launch::FORCE_PLAY);
        });
    }

    /// What a run would put into the game.
    fn planned_run(&mut self, ui: &mut egui::Ui, plan: &RunPlan)
    {
        let colors = colors(ui);
        let each = brought_by_mod(plan);
        figure_tiles(
            ui,
            &[
                Figure::new(&hints::launch::PLANNED_FILES, thousands(plan.files.total)),
                Figure::new(&hints::launch::PLANNED_SIZE, human_bytes(plan.total_bytes)),
                Figure::new(&hints::launch::PLANNED_MODS, thousands(each.len())),
                Figure::new(&hints::launch::PLANNED_SHARED, thousands(plan.overwrites.len())),
            ],
        );
        if !plan.missing_sources.is_empty()
        {
            let words = format!("{} not there any more, so it is not copied:", counted(plan.missing_sources.len(), "part of a mod is", "parts of mods are"));
            notice(ui, Icon::Warning, colors.danger, &format!("{words}\n{}", plan.missing_sources.join("\n"))).explained(&hints::launch::PLANNED_MISSING);
        }
        let largest = each.first().map_or(0, |brought| return brought.bytes);
        let list = LongList::new(ui, "planned-mods", [each.len(), FIRST_MODS]);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for brought in each.iter().take(list.shown(ui))
            {
                self.brought_line(ui, brought, largest);
            }
        });
        list.more_button(ui);
        let left_out = left_out(plan);
        if !left_out.is_empty()
        {
            let words = theme::muted(ui, format!("{}.", left_out.join("  \u{b7}  ")));
            ui.add(egui::Label::new(words).wrap()).explained(&hints::launch::LEFT_OUT);
        }
    }

    /// A mod with its share of what is copied. A click opens its details.
    fn brought_line(&mut self, ui: &mut egui::Ui, brought: &Brought, largest: u64)
    {
        let title = self.title_of_mod(&brought.mod_id);
        let thumbnail = self.mod_display(&brought.mod_id).thumbnail_path;
        let picture = thumbnail.as_deref().and_then(|path| return self.thumbnails.get_or_load(ui.ctx(), path)).map(|picture| return picture.id());
        let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click());
        let size = format!("{}, {}", counted(brought.files, "file", "files"), human_bytes(brought.bytes));
        let about = hints::launch::BROUGHT_MOD.named(title.clone()).about(size.clone());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{title}: {size}")));
        let colors = colors(ui);
        if response.hovered()
        {
            ui.painter().rect_filled(line, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, colors.text, 0.06));
        }
        let tile = Rect::from_min_size(pos2(line.left() + 4.0, line.center().y - TILE_SIDE / 2.0), Vec2::splat(TILE_SIDE));
        paint_mod_tile(ui, tile, [&brought.mod_id, &title], picture, 1.0);
        let from = tile.right() + 10.0;
        let to = line.right() - 6.0;
        let small = FontId::proportional(theme::SMALL_SIZE);
        let size = cut(ui, &size, small, colors.muted, SIZE_WIDTH);
        let name = cut(ui, &title, FontId::proportional(theme::BODY_SIZE), colors.text, to - SIZE_WIDTH - 10.0 - from);
        let words_at = line.top() + 5.0;
        ui.painter().galley(pos2(to - size.size().x, words_at + 1.0), size, colors.muted);
        ui.painter().galley(pos2(from, words_at), name, colors.text);
        // cast: allow a share of a bar needs no more precision than f32
        let share = if largest == 0 { 0.0 } else { (brought.bytes as f64 / largest as f64) as f32 };
        let bar = Rect::from_min_max(pos2(from, line.bottom() - 5.0 - BAR_HEIGHT), pos2(to, line.bottom() - 5.0));
        paint_bar(ui.painter(), bar, share, [colors.accent, theme::mixed(colors.surface, colors.line, 0.7)]);
        if response.explained(about).clicked()
        {
            self.open_mod_details(&brought.mod_id);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::views::shown_words::shown_words;

    fn root(mod_id: &str, files: usize, bytes: u64) -> crate::workspace::RunPlanRoot
    {
        return crate::workspace::RunPlanRoot {
            mod_id: mod_id.to_string(),
            load_order: 1,
            source: String::new(),
            target: String::new(),
            kind: String::new(),
            files,
            bytes,
            source_exists: true,
        };
    }

    #[test]
    fn a_mod_with_several_folders_is_one_line_and_the_largest_is_first()
    {
        let mut plan = RunPlan::default();
        plan.roots = vec![root("birds", 2, 10), root("trees", 5, 40), root("birds", 3, 50)];
        let brought = |mod_id: &str, files: usize, bytes: u64| return Brought { mod_id: mod_id.to_string(), files, bytes };
        assert_eq!(brought_by_mod(&plan), [brought("birds", 5, 60), brought("trees", 5, 40)]);
    }

    #[test]
    fn only_what_is_left_out_is_told()
    {
        let mut plan = RunPlan::default();
        assert!(left_out(&plan).is_empty());
        plan.files.skipped = 1;
        plan.files.suppressed = 28;
        assert_eq!(left_out(&plan), ["1 file is skipped in this profile", "28 files give way to another mod's"]);
    }

    #[test]
    fn a_check_says_what_stands_in_the_way_and_what_does_not()
    {
        let told = |blockers: &[&str], warnings: &[&str]| {
            let all = |texts: &[&str]| return texts.iter().map(|text| return (*text).to_string()).collect();
            let outcome = PreflightOutcome { blockers: all(blockers), warnings: all(warnings), overrides: Vec::new() };
            return shown_words(|context| {
                egui::CentralPanel::default().show(context, |ui| check_result(ui, &outcome, "Main"));
            });
        };
        assert!(told(&[], &[]).contains("Nothing stands in the way of Main."));
        assert!(told(&[], &["An old mod"]).contains("Nothing stands in the way of Main, with 1 warning."));
        let blocked = told(&["Two loaders"], &[]);
        assert!(blocked.contains("Two loaders") && !blocked.contains("Nothing stands"), "{blocked}");
    }
}
