//! What the health check found: what has to be mended and what needs a look as cards
//! that say all of it, then the notes, and at the end what was put aside.

use eframe::egui::{self, Color32, Sense, Vec2};
use std::path::{Path, PathBuf};
use super::super::super::state::UiTab;
use super::super::super::window::ManagerWindow;
use super::super::cards::{card, fold, overline};
use super::super::compact_text::{plainly, with_commands};
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::{ICON_SIDE, Icon, Weight, labeled_button};
use super::super::overview_tab::enabled_profile_count;
use super::super::page_parts::{LongList, counted, fold_card};
use super::super::paths::show_in_folder;
use crate::prelude::{DoctorReport, Finding, Severity};
use crate::theme::{self, colors};

/// How a finding stands on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Told
{
    Error,
    Warning,
    /// What only mods need, while none is on.
    ForMods,
    /// Something to read, with nothing wrong.
    Note,
    /// Only how the game is set up. These have a table of their own.
    Fact,
    PutAside,
}

impl Told
{
    fn of(finding: &Finding, has_mods_on: bool) -> Self
    {
        return match finding.severity
        {
            _ if finding.suppressed => Self::PutAside,
            Severity::Error => Self::Error,
            Severity::Warning if !has_mods_on && finding.is_need_of_mods() => Self::ForMods,
            Severity::Warning => Self::Warning,
            Severity::Info if finding.fact.is_some() => Self::Fact,
            Severity::Info => Self::Note,
        };
    }

    /// What that means for whoever plays.
    fn in_words(self) -> &'static str
    {
        return match self
        {
            Self::Error => "It has to be mended",
            Self::Warning => "It needs a look, and the game can be started",
            Self::ForMods => "Only mods need it, and none is on yet",
            Self::Note | Self::Fact => "Nothing is wrong with it",
            Self::PutAside => "It does not count",
        };
    }

    fn mark(self, ui: &egui::Ui) -> (Icon, Color32)
    {
        let colors = colors(ui);
        return match self
        {
            Self::Error => (Icon::Warning, colors.danger),
            Self::Warning => (Icon::Warning, colors.warning),
            Self::ForMods => (Icon::Library, colors.accent),
            Self::Note | Self::Fact => (Icon::Flag, colors.muted),
            Self::PutAside => (Icon::EyeOff, colors.muted),
        };
    }
}

/// The findings of one kind with their places in the report, those that can be mended
/// here first.
pub(super) fn of_kind(report: &DoctorReport, kind: Told, has_mods_on: bool) -> impl Iterator<Item = (usize, &Finding)>
{
    let mut found: Vec<(usize, &Finding)> = report.findings.iter().enumerate().filter(|(_, finding)| return Told::of(finding, has_mods_on) == kind).collect();
    found.sort_by_key(|(_, finding)| return finding.install_from.is_none());
    return found.into_iter();
}

/// What somebody asked for at a finding.
#[derive(Clone, Debug, PartialEq, Eq)]
enum FindingAsk
{
    /// Put the loader files of this mod into the game folder.
    Install(String),
    Recover,
    Open(UiTab),
    ShowFile(PathBuf),
    /// Do not tell it again, or tell it again.
    PutAside(usize, bool),
}

/// The page where more of a finding stands, by what it is about, and the button that leads there.
fn page_of(category: &str) -> Option<(UiTab, Icon, &'static Hint)>
{
    return match category
    {
        "run" => Some((UiTab::Telemetry, Icon::Telemetry, &hints::health::SEE_RUNS)),
        "saves" => Some((UiTab::Saves, Icon::Saves, &hints::health::OPEN_SAVES)),
        "library" | "local-packages" => Some((UiTab::Mods, Icon::Library, &hints::health::OPEN_LIBRARY)),
        _ => None,
    };
}

/// The first file that a finding names and that is there.
fn file_of(finding: &Finding, game_root: &Path) -> Option<PathBuf>
{
    let named = finding.evidence.iter().chain([&finding.detail]).map(|line| return line.trim().trim_start_matches("path: "));
    let is_path = |line: &&str| return line.contains(['/', '\\']) && !line.contains('\n') && line.len() < 260;
    return named.filter(is_path).map(|line| return game_root.join(line)).find(|path| return path.exists());
}

/// What the page needs besides the report.
struct FindingLook<'a>
{
    game_root: PathBuf,
    window: &'a ManagerWindow,
    has_mods_on: bool,
}

impl ManagerWindow
{
    /// Go to the Health page and open the finding with this id there, as soon as the
    /// game was checked.
    pub(crate) fn open_finding(&mut self, finding: &str)
    {
        self.asked_finding = Some(finding.to_string());
        self.tab = UiTab::Health;
    }

    pub(in crate::views) fn findings_list(&mut self, ui: &mut egui::Ui)
    {
        if self.doctor.is_none()
        {
            return;
        }
        let asked = self.asked_finding.take();
        let Some(report) = &self.doctor else
        {
            return;
        };
        let has_mods_on = enabled_profile_count(self) > 0;
        let look = FindingLook { game_root: self.game_root(), window: self, has_mods_on };
        let mut asks = Vec::new();
        for (kind, title) in [(Told::Error, &hints::health::ERRORS), (Told::Warning, &hints::health::WARNINGS), (Told::ForMods, &hints::health::FOR_MODS)]
        {
            let found: Vec<(usize, &Finding)> = of_kind(report, kind, has_mods_on).collect();
            if found.is_empty()
            {
                continue;
            }
            overline(ui, title);
            let list = LongList::new(ui, title.name, [found.len(), super::HEALTH_LIST_LIMIT]);
            let shown = if asked.is_some() { found.len() } else { list.shown(ui) };
            for (place, finding) in found.into_iter().take(shown)
            {
                let is_asked_for = asked.as_deref() == Some(finding.id.as_str());
                asks.extend(open_card(ui, &look, (place, finding), is_asked_for));
            }
            list.more_button(ui);
        }
        let notes: Vec<(usize, &Finding)> = of_kind(report, Told::Note, has_mods_on).collect();
        if !notes.is_empty()
        {
            overline(ui, &hints::health::NOTES);
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let list = LongList::new(ui, "notes", [notes.len(), super::HEALTH_LIST_LIMIT]);
            for (place, finding) in notes.into_iter().take(list.shown(ui))
            {
                let (icon, color) = Told::Note.mark(ui);
                let [title, about] = [&finding.title, &finding.detail].map(|text| return plainly(text));
                let key = format!("{} {place}", finding.id);
                let is_asked_for = asked.as_deref() == Some(finding.id.as_str());
                fold_card(icon, hints::health::NOTE.named(&title), &about).keyed(&key).colored(color).asked_for(is_asked_for).told_inside().show(ui, |ui| {
                    asks.extend(body(ui, &look, (place, finding)));
                });
            }
            list.more_button(ui);
            put_aside(ui, report, &mut asks);
        });
        for ask in asks
        {
            self.follow_finding_ask(ask);
        }
    }

    fn follow_finding_ask(&mut self, ask: FindingAsk)
    {
        match ask
        {
            FindingAsk::Install(mod_id) => self.request_install_loader_files(&mod_id),
            FindingAsk::Recover => self.request_recover_install(),
            FindingAsk::Open(tab) => self.tab = tab,
            FindingAsk::ShowFile(path) => show_in_folder(&path),
            FindingAsk::PutAside(place, is_aside) => self.put_finding_aside(place, is_aside),
        }
    }
}

/// A finding that somebody has to act on, with all it says.
fn open_card(ui: &mut egui::Ui, look: &FindingLook<'_>, (place, finding): (usize, &Finding), is_asked_for: bool) -> Option<FindingAsk>
{
    let kind = Told::of(finding, look.has_mods_on);
    let (icon, color) = kind.mark(ui);
    let title = plainly(&finding.title);
    let said = hints::health::FINDING.named(&title).now(kind.in_words());
    let drawn = ui.scope(|ui| {
        return card(ui, |ui| {
            ui.horizontal_top(|ui| {
                let (tile, sign) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                sign.explained(said.clone());
                let ground = theme::mixed(colors(ui).surface, color, 0.2);
                ui.painter().rect_filled(tile, egui::CornerRadius::same(theme::CONTROL_CORNER), ground);
                icon.paint(ui.painter(), tile.center(), ICON_SIDE, theme::ink(ui, color));
                ui.add_space(4.0);
                return ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.add(egui::Label::new(theme::strong(ui, title.as_str(), theme::SUBTITLE_SIZE)).wrap()).explained(said);
                    return body(ui, look, (place, finding));
                }).inner;
            }).inner
        });
    });
    if is_asked_for
    {
        ui.scroll_to_rect(drawn.response.rect, Some(egui::Align::Center));
    }
    return drawn.inner;
}

/// What a finding tells below its title, what helps, and what can be done from here.
fn body(ui: &mut egui::Ui, look: &FindingLook<'_>, (place, finding): (usize, &Finding)) -> Option<FindingAsk>
{
    let mut ask = None;
    if !finding.detail.is_empty()
    {
        ui.add(egui::Label::new(with_commands(ui, &finding.detail)).wrap()).explained(&hints::health::WHAT_IT_MEANS);
    }
    if let Some(fix) = &finding.suggested_fix
    {
        ui.horizontal_top(|ui| {
            Icon::Advice.show(ui, ICON_SIDE, colors(ui).accent).explained(&hints::health::WHAT_HELPS);
            ui.add(egui::Label::new(with_commands(ui, fix)).wrap()).explained(&hints::health::WHAT_HELPS);
        });
    }
    // Names of files and numbers, for whoever looks closer.
    let evidence: Vec<&String> = finding.evidence.iter().filter(|line| return !finding.detail.contains(line.as_str())).collect();
    if evidence.len() > EVIDENCE_AT_ONCE
    {
        let title = theme::muted(ui, counted(evidence.len(), "line", "lines"));
        fold(title).id_salt(("evidence", place)).show(ui, |ui| lines_of(ui, &evidence)).header_response.explained(&hints::health::EVIDENCE);
    }
    else
    {
        lines_of(ui, &evidence);
    }
    ui.horizontal_wrapped(|ui| {
        if let Some(mod_id) = &finding.install_from
        {
            let from = look.window.title_of_mod(mod_id);
            let hint = hints::health::INSTALL.now(format!("The files come from {from}"));
            if labeled_button(ui, Icon::Import, "Install\u{2026}", Weight::Main).explained(hint).clicked()
            {
                ask = Some(FindingAsk::Install(mod_id.clone()));
            }
        }
        if finding.id == "install.interrupted"
            && labeled_button(ui, Icon::Undo, "Undo the install\u{2026}", Weight::Main).explained(&hints::health::UNDO_INSTALL).clicked()
        {
            ask = Some(FindingAsk::Recover);
        }
        if let Some((tab, icon, hint)) = page_of(&finding.category)
            && labeled_button(ui, icon, hint.name, Weight::Plain).explained(hint).clicked()
        {
            ask = Some(FindingAsk::Open(tab));
        }
        // The disk is asked once for each finding, and not in every frame.
        let known = egui::Id::new(("file of finding", place, &finding.id, &look.game_root));
        let file = ui.data_mut(|data| return data.get_temp_mut_or_insert_with(known, || return file_of(finding, &look.game_root)).clone());
        if let Some(file) = file
            && labeled_button(ui, Icon::Folder, "Show the file", Weight::Plain).explained(hints::health::SHOW_FILE.now(file.display().to_string())).clicked()
        {
            ask = Some(FindingAsk::ShowFile(file));
        }
        if finding.severity != Severity::Error
            && labeled_button(ui, Icon::EyeOff, "Hide this", Weight::Plain).explained(&hints::health::PUT_ASIDE).clicked()
        {
            ask = Some(FindingAsk::PutAside(place, true));
        }
    });
    return ask;
}

/// More lines than this are folded.
const EVIDENCE_AT_ONCE: usize = 3;

fn lines_of(ui: &mut egui::Ui, lines: &[&String])
{
    let color = colors(ui).muted;
    for line in lines
    {
        ui.add(egui::Label::new(egui::RichText::new(line.as_str()).monospace().size(theme::SMALL_SIZE).color(color)).wrap()).explained(&hints::health::EVIDENCE);
    }
}

/// What does not count: what the user put aside, and what is known as harmless.
fn put_aside(ui: &mut egui::Ui, report: &DoctorReport, asks: &mut Vec<FindingAsk>)
{
    let found: Vec<(usize, &Finding)> = of_kind(report, Told::PutAside, true).collect();
    if found.is_empty()
    {
        return;
    }
    let state = counted(found.len(), "finding that does not count", "findings that do not count");
    let (icon, color) = Told::PutAside.mark(ui);
    fold_card(icon, hints::health::PUT_ASIDE_LIST.named("Put aside"), &state).keyed("put_aside").colored(color).show(ui, |ui| {
        let list = LongList::new(ui, "put_aside", [found.len(), super::HEALTH_LIST_LIMIT]);
        for (place, finding) in found.into_iter().take(list.shown(ui))
        {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !finding.put_aside
                    {
                        ui.label(theme::muted(ui, "known as harmless")).explained(&hints::health::KNOWN_HARMLESS);
                    }
                    else if labeled_button(ui, Icon::Undo, "Tell it again", Weight::Plain).explained(&hints::health::TELL_AGAIN).clicked()
                    {
                        asks.push(FindingAsk::PutAside(place, false));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let title = plainly(&finding.title);
                        ui.add(egui::Label::new(title.as_str()).truncate()).explained(hints::health::ASIDE_FINDING.named(&title).now(plainly(&finding.detail)));
                    });
                });
            });
        }
        list.more_button(ui);
    });
}

#[cfg(test)]
mod tests;
