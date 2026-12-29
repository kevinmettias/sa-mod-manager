//! What the health check comes to, in one line at the top of the page.

use eframe::egui::{self, Align, Color32, Layout, Sense, Vec2, vec2};
use super::super::super::window::ManagerWindow;
use super::super::cards::card;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{counted, told};
use super::super::overview_tab::enabled_profile_count;
use super::explained_whole;
use super::findings::{Told, of_kind};
use crate::prelude::DoctorReport;
use crate::theme::{self, colors};

const MARK: f32 = 46.0;
const MARK_ICON: f32 = 24.0;

/// How much of its colour the ground of the mark has.
const GROUND: f32 = 0.18;

struct Verdict
{
    icon: Icon,
    color: Color32,
    title: String,
    about: String,
}

fn verdict_of(report: &DoctorReport, has_mods_on: bool, colors: &theme::Colors) -> Verdict
{
    let count = |kind: Told| return of_kind(report, kind, has_mods_on).count();
    let (errors, warnings, for_mods) = (count(Told::Error), count(Told::Warning), count(Told::ForMods));
    let things = |count: usize, one: &str, several: &str| return if count == 1 { format!("1 thing {one}") } else { format!("{count} things {several}") };
    if errors > 0
    {
        let others = if warnings > 0 { format!(" {} besides.", things(warnings, "needs a look", "need a look")) } else { String::new() };
        return Verdict {
            icon: Icon::Warning,
            color: colors.danger,
            title: things(errors, "has to be mended", "have to be mended"),
            about: format!("The game, or a mod that is on, does not work as it is.{others}"),
        };
    }
    if warnings > 0
    {
        return Verdict {
            icon: Icon::Warning,
            color: colors.warning,
            title: things(warnings, "needs a look", "need a look"),
            about: "You can play. What is told below may not work as it should.".to_string(),
        };
    }
    let about = match for_mods
    {
        0 => "Nothing in the game, its mods or its saves has to be mended.".to_string(),
        some => format!("The game can be played as it is. {} before the first mod.", things(some, "is to be set up", "are to be set up")),
    };
    return Verdict { icon: Icon::Check, color: colors.done, title: "Everything is in order".to_string(), about };
}

impl ManagerWindow
{
    pub(super) fn verdict_card(&mut self, ui: &mut egui::Ui)
    {
        let colors = colors(ui);
        let verdict = match (&self.doctor, self.health_check.failure())
        {
            (Some(report), _) => Some(verdict_of(report, enabled_profile_count(self) > 0, &colors)),
            (None, Some(reason)) =>
            {
                Some(Verdict { icon: Icon::Warning, color: colors.danger, title: "The game could not be checked".to_string(), about: super::super::compact_text::as_sentence(reason) })
            }
            (None, None) => None,
        };
        let waiting = self.doctor.as_ref().map(|report| return report.safe_fixes.clone()).unwrap_or_default();
        let mut is_fix_asked = false;
        card(ui, |ui| {
            let Some(verdict) = &verdict else
            {
                explained_whole(ui, &hints::health::CHECKING, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(MARK_ICON));
                        told(ui, "Looking at the game, its mods and its saves");
                    });
                });
                return;
            };
            let said = hints::health::VERDICT.named(&verdict.title).now(&verdict.about);
            ui.horizontal(|ui| {
                ui.set_min_height(MARK);
                let (mark, sign) = ui.allocate_exact_size(Vec2::splat(MARK), Sense::hover());
                sign.explained(said.clone());
                ui.painter().circle_filled(mark.center(), MARK / 2.0, theme::mixed(colors.surface, verdict.color, GROUND));
                verdict.icon.paint(ui.painter(), mark.center(), MARK_ICON, theme::ink(ui, verdict.color));
                ui.add_space(6.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !waiting.is_empty()
                    {
                        let label = format!("Apply {}", counted(waiting.len(), "safe fix", "safe fixes"));
                        let hint = hints::health::SAFE_FIXES.named(&label).now(waiting.join("\n"));
                        is_fix_asked = labeled_button(ui, Icon::Check, &label, Weight::Main).explained(hint).clicked();
                    }
                    let words = vec2(ui.available_width(), MARK);
                    ui.allocate_ui_with_layout(words, Layout::top_down(Align::Min).with_main_align(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add_space(2.0);
                        ui.add(egui::Label::new(theme::strong(ui, verdict.title.as_str(), theme::TITLE_SIZE)).truncate()).explained(said.clone());
                        ui.add(egui::Label::new(theme::muted(ui, verdict.about.as_str())).truncate()).explained(said);
                    });
                });
            });
        });
        if is_fix_asked
        {
            self.apply_doctor_fixes();
        }
    }
}
