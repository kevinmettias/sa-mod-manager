//! The states that a save set had, the newest first: when each was kept and why, what is
//! known of its saves, and what came between one of them and the present one.

use eframe::egui::{self, Margin};
use super::SetWish;
use super::super::super::cards::fold;
use super::super::super::chips::badge;
use super::super::super::hint::Explained;
use super::super::super::hints;
use super::super::super::icons::{Icon, Weight, labeled_button};
use super::super::super::moments::when;
use super::super::super::page_parts::{ListLine, counted, picker, text_field, told, told_line};
use super::super::{COMPACT_FIELD_WIDTH, SaveSetDiff, SaveSetIndex};
use crate::prelude::{SaveSetRevision, human_bytes};
use crate::theme::{self, colors};
use crate::window::{SavePanelState, UiInputs};

/// The lines of a set stand so far in from its own line.
const INDENT: i8 = 26;

/// So many states are listed before somebody asks for the rest.
const FIRST_STATES: usize = 6;

/// So many files are named of a comparison.
const NAMED_FILES: usize = 8;

pub(super) fn state_list(ui: &mut egui::Ui, panel: &mut SavePanelState, inputs: &mut UiInputs, wish: &mut Option<SetWish>)
{
    let Some(index) = panel.detail.clone() else
    {
        return;
    };
    egui::Frame::new().inner_margin(Margin { left: INDENT, right: 0, top: 2, bottom: 8 }).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        if index.revisions.is_empty()
        {
            told(ui, "Nothing was kept in this set yet.");
            return;
        }
        let id = egui::Id::new(("save_set_states", &index.name));
        let is_whole = ui.data(|data| return data.get_temp::<bool>(id)).unwrap_or(false);
        let most = if is_whole { usize::MAX } else { FIRST_STATES };
        for state in index.revisions.iter().rev().take(most)
        {
            state_line(ui, &index, state, panel.diff_report.as_ref(), wish);
            if let Some(diff) = panel.diff_report.as_ref().filter(|diff| return diff.from == state.id)
            {
                comparison(ui, diff);
            }
        }
        let more = index.revisions.len().saturating_sub(FIRST_STATES);
        if more > 0
        {
            let word = if is_whole { "Show fewer".to_string() } else { format!("and {more} more") };
            if ui.link(word).explained(&hints::health::MORE_STATES).clicked()
            {
                ui.data_mut(|data| data.insert_temp(id, !is_whole));
            }
        }
        files_of_other_tools(ui, &index, panel, inputs, wish);
    });
}

/// Where a state came from, in words.
fn origin_in_words(state: &SaveSetRevision) -> String
{
    return match state.source.as_str()
    {
        "session" => "kept after a game".to_string(),
        "live" => "copied from the game's own saves".to_string(),
        "edited" => "changed in the save editor".to_string(),
        "recovered" => "recovered from a game that was cut off".to_string(),
        "empty" => "begun without a save".to_string(),
        "branch" => state.reason.strip_prefix("branched from ").and_then(|from| return from.split('/').next()).map_or_else(
            || return "copied from another set".to_string(),
            |set| return format!("copied from {set}"),
        ),
        _ => state.reason.clone(),
    };
}

fn icon_of(state: &SaveSetRevision) -> Icon
{
    return match state.source.as_str()
    {
        "session" => Icon::Play,
        "edited" => Icon::Edit,
        "recovered" => Icon::Undo,
        "external" => Icon::Import,
        "branch" => Icon::Copy,
        _ => Icon::Saves,
    };
}

/// `Ryder, money 198, missions 135`.
fn facts_in_words(state: &SaveSetRevision) -> Option<String>
{
    let save = state.save_metadata.as_ref()?;
    let facts = save.facts.summary();
    let parts: Vec<&str> = [save.name.as_deref(), Some(facts.as_str())].into_iter().flatten().filter(|part| return !part.is_empty()).collect();
    return (!parts.is_empty()).then(|| return parts.join(", "));
}

fn state_line(ui: &mut egui::Ui, index: &SaveSetIndex, state: &SaveSetRevision, shown: Option<&SaveSetDiff>, wish: &mut Option<SetWish>)
{
    let is_active = index.active.as_deref() == Some(state.id.as_str());
    let title = when(state.captured_unix);
    let origin = origin_in_words(state);
    let known = [state.label.clone(), Some(origin.clone()), facts_in_words(state)];
    let about = known.into_iter().flatten().collect::<Vec<String>>().join("  \u{b7}  ");
    let color = if is_active { colors(ui).accent } else { colors(ui).muted };
    let line = ListLine { icon: icon_of(state), color, title: &title, told: &about, is_chosen: is_active };
    let mut is_on_badge = false;
    let response = line.show(ui, |ui| {
        if is_active
        {
            is_on_badge = badge(ui, "Goes on from here", color).explained(&hints::health::STATE_IS_ACTIVE).contains_pointer();
            return;
        }
        let Some(active) = &index.active else
        {
            return;
        };
        let is_shown = shown.is_some_and(|diff| return diff.from == state.id);
        let hint = if is_shown { &hints::health::COMPARE_CLOSE } else { &hints::health::COMPARE_STATE };
        if labeled_button(ui, if is_shown { Icon::Close } else { Icon::Clock }, hint.name, Weight::Plain).explained(hint).clicked()
        {
            *wish = Some(if is_shown { SetWish::EndCompare } else { SetWish::Compare { from: state.id.clone(), to: active.clone() } });
        }
    });
    if !is_on_badge
    {
        let files = counted(state.file_count, "file", "files");
        let now = format!("{about}\n{files}, {}\nIts number is {}", human_bytes(state.total_bytes), state.id);
        response.explained(hints::health::STATE.named(&title).now(now));
    }
}

/// What came between a state and the present one.
fn comparison(ui: &mut egui::Ui, diff: &SaveSetDiff)
{
    let ground = theme::mixed(colors(ui).surface, colors(ui).sunken, 0.6);
    let frame = egui::Frame::new().fill(ground).corner_radius(theme::CONTROL_CORNER).inner_margin(Margin::symmetric(12, 8));
    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        told_line(ui, &files_in_words(diff)).explained(&hints::health::DIFF_TOTAL);
        if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
        {
            let known = before.facts.beside(&after.facts);
            for (name, before, after) in known.iter().filter(|(_, before, after)| return before != after)
            {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let name = ui.label(theme::muted(ui, name.as_str()));
                    let values = ui.label(theme::strong(ui, format!("{before} \u{2192} {after}"), theme::BODY_SIZE));
                    name.union(values).explained(&hints::health::DIFF_PROGRESS);
                });
            }
        }
        let files = named_files(diff);
        let rest = files.len().saturating_sub(NAMED_FILES);
        for (file, what) in files.into_iter().take(NAMED_FILES)
        {
            told_line(ui, &format!("{file}: {what}")).explained(&hints::health::DIFF_FILE);
        }
        if rest > 0
        {
            told(ui, &format!("and {} more", counted(rest, "file", "files")));
        }
    });
}

/// `1 file is new, 2 changed, 3 are the same`.
fn files_in_words(diff: &SaveSetDiff) -> String
{
    let files = &diff.files;
    if files.added.saturating_add(files.removed).saturating_add(files.changed) == 0
    {
        return "Nothing changed: every save file is the same as in the state that the next game goes on from.".to_string();
    }
    let part = |count: usize, one: &str, many: &str| return (count > 0).then(|| return if count == 1 { format!("1 save file {one}") } else { format!("{count} save files {many}") });
    let parts = [part(files.added, "is new", "are new"), part(files.changed, "changed", "changed"), part(files.removed, "is gone", "are gone"), part(files.unchanged, "is the same", "are the same")];
    return format!("Since then: {}.", parts.into_iter().flatten().collect::<Vec<String>>().join(", "));
}

/// Every file that differs, and what became of it.
fn named_files(diff: &SaveSetDiff) -> Vec<(String, &'static str)>
{
    let mut files = Vec::new();
    for root in &diff.roots
    {
        files.extend(root.added.iter().map(|file| return (file.path.clone(), "new")));
        files.extend(root.changed.iter().map(|change| return (change.path.clone(), "changed")));
        files.extend(root.removed.iter().map(|file| return (file.path.clone(), "gone")));
    }
    return files;
}

/// Recordings, emulator states and other files that belong to a state: seldom needed, so
/// they are folded away.
fn files_of_other_tools(ui: &mut egui::Ui, index: &SaveSetIndex, panel: &mut SavePanelState, inputs: &mut UiInputs, wish: &mut Option<SetWish>)
{
    let folded = fold(theme::muted(ui, hints::health::OTHER_TOOLS.name)).id_salt(("save_set_tools", &index.name)).show_unindented(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(text_field(&mut inputs.artifact_provider).hint_text("Tool").desired_width(COMPACT_FIELD_WIDTH)).explained(&hints::health::PROVIDER);
            ui.add(text_field(&mut inputs.artifact_format).hint_text("Form, if you like").desired_width(COMPACT_FIELD_WIDTH)).explained(&hints::health::FORMAT);
            let is_told = !inputs.artifact_provider.trim().is_empty();
            let no_tool = if is_told { "" } else { "Name the tool in the first field" };
            let import = ui.add_enabled_ui(is_told, |ui| return labeled_button(ui, Icon::Import, hints::health::IMPORT_SNAPSHOT.name, Weight::Plain)).inner;
            if import.explained(hints::health::IMPORT_SNAPSHOT.refused(no_tool)).clicked()
            {
                *wish = Some(SetWish::Import(index.name.clone()));
            }
            let chosen = panel.linked_state.clone().and_then(|id| return index.revisions.iter().find(|state| return state.id == id));
            let shown = chosen.map_or_else(|| return "a state".to_string(), |state| return when(state.captured_unix));
            let choice = picker("save_set_linked_state").selected_text(shown).show_ui(ui, |ui| {
                for state in index.revisions.iter().rev()
                {
                    let is_chosen = panel.linked_state.as_deref() == Some(state.id.as_str());
                    if ui.selectable_label(is_chosen, when(state.captured_unix)).explained(hints::health::LINKED_STATE.now(origin_in_words(state))).clicked()
                    {
                        panel.linked_state = Some(state.id.clone());
                    }
                }
            });
            choice.response.explained(&hints::health::LINKED_STATE);
            let can_link = is_told && chosen.is_some();
            let link = ui.add_enabled_ui(can_link, |ui| return labeled_button(ui, Icon::Link, hints::health::LINK_FILE.name, Weight::Plain)).inner;
            if link.explained(hints::health::LINK_FILE.refused(no_tool)).clicked()
                && let Some(state) = chosen
            {
                *wish = Some(SetWish::Link { set: index.name.clone(), state: state.id.clone() });
            }
        });
        for state in index.revisions.iter().rev()
        {
            for file in &state.linked_artifacts
            {
                let about = format!("From {}, belongs to the state of {}", file.provider, when(state.captured_unix));
                let line = ListLine { icon: Icon::Link, color: colors(ui).muted, title: &file.path, told: &about, is_chosen: false };
                let response = line.show(ui, |ui| {
                    if labeled_button(ui, Icon::Remove, hints::health::UNLINK_FILE.name, Weight::Plain).explained(&hints::health::UNLINK_FILE).clicked()
                    {
                        *wish = Some(SetWish::Unlink {
                            set: index.name.clone(),
                            state: state.id.clone(),
                            provider: file.provider.clone(),
                            path: std::path::PathBuf::from(&file.path),
                        });
                    }
                });
                response.explained(hints::health::LINKED_FILE.now(format!("{}\n{}", file.path, file.sha256)));
            }
        }
    });
    folded.header_response.explained(&hints::health::OTHER_TOOLS);
}

#[cfg(test)]
pub(super) mod tests
{
    use super::*;

    pub(in super::super) fn state(id: &str, source: &str, reason: &str) -> SaveSetRevision
    {
        return serde_json::from_value(serde_json::json!({
            "id": id, "captured_unix": 1_796_937_510_u64, "reason": reason, "source": source, "roots": [], "file_count": 2, "total_bytes": 2048,
        }))
        .expect("a state");
    }

    #[test]
    fn a_state_says_where_it_came_from_in_plain_words()
    {
        assert_eq!(origin_in_words(&state("1", "session", "managed session end")), "kept after a game");
        assert_eq!(origin_in_words(&state("2", "branch", "branched from july/rev-1")), "copied from july");
        assert_eq!(origin_in_words(&state("3", "external", "played without the manager")), "played without the manager");
    }

    #[test]
    fn a_comparison_counts_only_what_there_is()
    {
        let diff = |[added, removed, changed, unchanged]: [usize; 4]| {
            let mut diff = SaveSetDiff { save_set: String::new(), from: String::new(), to: String::new(), roots: Vec::new(), from_save: None, to_save: None, files: Default::default() };
            (diff.files.added, diff.files.removed, diff.files.changed, diff.files.unchanged) = (added, removed, changed, unchanged);
            return files_in_words(&diff);
        };
        assert_eq!(diff([1, 0, 2, 0]), "Since then: 1 save file is new, 2 save files changed.");
        assert!(diff([0, 0, 0, 4]).starts_with("Nothing changed"));
    }
}
