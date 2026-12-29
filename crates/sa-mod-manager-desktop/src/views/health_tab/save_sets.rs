//! Save sets and sessions: snapshots, profile binding, revision diffs, artifact links and interrupted sessions.

use eframe::egui;
use super::super::chips::badge;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use crate::theme::colors;
use super::super::page_parts::{ListLine, counted, fold_card, text_field};
use super::super::super::window::ManagerWindow;
use super::{MEDIUM_FIELD_WIDTH, COMPACT_FIELD_WIDTH, SaveSession, read_save_set_index, diff_save_revisions, SaveSetIndex, SaveSetDiff};

pub(in crate::views) const SESSION_LIST_LIMIT: usize = 8;

impl ManagerWindow
{

    pub(in crate::views) fn health_save_sets_panel(&mut self, ui: &mut egui::Ui)
    {
        let count = format!("{} save sets, each with its revisions", self.save_panel.sets.len());
        fold_card(Icon::Saves, &hints::health::SAVE_SETS, &count).show(ui, |ui| {
            let sets = self.save_panel.sets.clone();
            let sessions = self.save_panel.sessions.clone();
            let revisions = self.save_panel.detail.as_ref().map(|index| {
                (
                    index.name.clone(),
                    index.revisions.clone(),
                    index.active.clone(),
                )
            });
            let bound_set = self.selected_profile_save_set();
            let selected_profile = self.selected_profile.clone();
            let mut refresh = false;
            let mut recover = false;
            let mut create = false;
            let mut capture = false;
            let mut unbind = false;
            let mut bind: Option<String> = None;
            let mut load_set: Option<String> = None;
            let mut run_diff = false;
            let mut link_artifact: Option<(String, String)> = None;
            let mut unlink_artifact: Option<(String, String, String, std::path::PathBuf)> =
                None;
            let mut import_snapshot: Option<String> = None;
            ui.horizontal(|ui| {
                if ui
                    .button("Refresh")
                    .explained(&hints::health::SETS_READ)
                    .clicked()
                {
                    refresh = true;
                }
                ui.add(
                    text_field(&mut self.inputs.save.new_set)
                        .hint_text("new save set")
                        .desired_width(MEDIUM_FIELD_WIDTH),
                ).explained(&hints::health::SET_NAME);
                let why_not = if self.inputs.save.new_set.trim().is_empty() { "Type a name for the new set first" } else { "" };
                if ui
                    .button("Create from live")
                    .explained(hints::health::SET_CREATE.refused(why_not))
                    .clicked()
                {
                    create = true;
                }
            });
            match &bound_set
            {
                Some(set) =>
                {
                    ui.weak(format!("{selected_profile} binds {set}")).explained(&hints::health::BOUND_SET);
                    ui.horizontal(|ui| {
                        if ui
                            .button("Capture live into bound set")
                            .explained(&hints::health::CAPTURE)
                            .clicked()
                        {
                            capture = true;
                        }
                        if ui.button("Unbind").explained(&hints::health::UNBIND).clicked()
                        {
                            unbind = true;
                        }
                    });
                }
                None =>
                {
                    ui.weak(format!(
                        "{selected_profile} does not bind a save set"
                    )).explained(&hints::health::BOUND_SET);
                }
            }
            if sets.is_empty()
            {
                ui.weak("No save sets.");
            }
            for set in &sets
            {
                let is_bound = bound_set.as_deref() == Some(set.name.as_str());
                let about = format!("{}  ·  goes on from {}", counted(set.revisions, "revision", "revisions"), set.active.as_deref().unwrap_or("none"));
                let color = if is_bound { colors(ui).accent } else { colors(ui).muted };
                let line = ListLine { icon: Icon::Saves, color, title: &set.name, told: &about, is_chosen: is_bound };
                let mut is_on_badge = false;
                let response = line.show(ui, |ui| {
                    if labeled_button(ui, Icon::Clock, "Revisions", Weight::Plain).explained(&hints::health::SET_REVISIONS).clicked()
                    {
                        load_set = Some(set.name.clone());
                    }
                    if is_bound
                    {
                        is_on_badge = badge(ui, "This profile's", color).explained(&hints::health::SET_IS_OURS).contains_pointer();
                    }
                    else if labeled_button(ui, Icon::Check, "Bind", Weight::Plain).explained(&hints::health::BIND).clicked()
                    {
                        bind = Some(set.name.clone());
                    }
                });
                // Of two hints for one place the first would never be seen.
                if !is_on_badge
                {
                    response.explained(hints::health::SAVE_SET.named(&set.name).now(&about));
                }
            }
            if let Some((name, revisions, active)) = &revisions
            {
                ui.separator();
                let title = format!("Revisions of {name}");
                ui.label(&title).explained(hints::health::REVISIONS_OF.named(&title));
                if revisions.is_empty()
                {
                    ui.weak("No revisions.");
                }
                let no_provider = if self.inputs.artifact_provider.trim().is_empty() { "The field for the provider is empty" } else { "" };
                ui.horizontal(|ui| {
                    ui.weak("From / To").explained(&hints::health::FROM_TO);
                    ui.weak("revision").explained(&hints::health::REVISION_COLUMN);
                    ui.label("link artifact as:").explained(&hints::health::ARTIFACT_LABEL);
                    ui.add(
                        text_field(&mut self.inputs.artifact_provider)
                            .hint_text("provider")
                            .desired_width(COMPACT_FIELD_WIDTH),
                    ).explained(&hints::health::PROVIDER);
                    ui.add(
                        text_field(&mut self.inputs.artifact_format)
                            .hint_text("format")
                            .desired_width(COMPACT_FIELD_WIDTH),
                    ).explained(&hints::health::FORMAT);
                    if ui
                        .button("Import snapshot…")
                        .explained(hints::health::IMPORT_SNAPSHOT.refused(no_provider))
                        .clicked()
                    {
                        import_snapshot = Some(name.clone());
                    }
                });
                for revision in revisions
                {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.save_panel.diff_from, Some(revision.id.clone()), "").explained(hints::health::REVISION_FROM.now(&revision.id));
                        ui.radio_value(&mut self.save_panel.diff_to, Some(revision.id.clone()), "").explained(hints::health::REVISION_TO.now(&revision.id));
                        ui.label(format!(
                            "{} {} [{}] {}{}{}{}",
                            revision.id,
                            revision.reason,
                            revision.source,
                            revision
                                .label
                                .as_deref()
                                .map(|label| format!("— {label} "))
                                .unwrap_or_default(),
                            if active.as_deref() == Some(revision.id.as_str())
                            {
                                "(active)"
                            }
                            else
                            {
                                ""
                            },
                            if revision.linked_artifacts.is_empty()
                            {
                                String::new()
                            }
                            else
                            {
                                format!(
                                    " · artifacts: {}",
                                    revision
                                        .linked_artifacts
                                        .iter()
                                        .map(|artifact| artifact.provider.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            },
                            revision
                                .save_metadata
                                .as_ref()
                                .map(|metadata| return format!(" · {}", metadata.facts.summary()))
                                .unwrap_or_default()
                        )).explained(hints::health::REVISION.named(&revision.id));
                        if ui
                            .small_button("Link…")
                            .explained(hints::health::LINK_ARTIFACT.refused(no_provider))
                            .clicked()
                        {
                            link_artifact = Some((name.clone(), revision.id.clone()));
                        }
                        for artifact in &revision.linked_artifacts
                        {
                            if ui
                                .small_button(format!("× {}", artifact.provider))
                                .explained(hints::health::UNLINK_ARTIFACT.now(format!(
                                    "{}\n{}",
                                    artifact.path,
                                    artifact.sha256
                                )))
                                .clicked()
                            {
                                unlink_artifact = Some((
                                    name.clone(),
                                    revision.id.clone(),
                                    artifact.provider.clone(),
                                    std::path::PathBuf::from(&artifact.path),
                                ));
                            }
                        }
                    });
                }
                let are_both_chosen = self.save_panel.diff_from.is_some() && self.save_panel.diff_to.is_some();
                let why_not = if are_both_chosen { "" } else { "Mark one line in each of the two columns first" };
                if ui
                    .add_enabled(are_both_chosen, egui::Button::new("Diff selected"))
                    .explained(hints::health::DIFF.refused(why_not))
                    .clicked()
                {
                    run_diff = true;
                }
                let diff_report = self.save_panel.diff_report.clone();
                if let Some(diff) = &diff_report
                {
                    render_save_set_diff(ui, diff);
                }
            }
            let active: Vec<&SaveSession> = sessions
                .iter()
                .filter(|session| return session.state != "finalized" && !session.is_in_play())
                .collect();
            if let Some(played) = sessions.iter().find(|session| return session.is_in_play())
            {
                ui.weak(format!("The game plays on the set {}. Its saves are kept when it closes.", played.save_set)).explained(&hints::health::IN_PLAY);
            }
            if active.is_empty()
            {
                ui.weak("No interrupted save session.").explained(&hints::health::NOTHING_INTERRUPTED);
            }
            else
            {
                let warn = ui.visuals().warn_fg_color;
                for session in &active
                {
                    ui.colored_label(
                        warn,
                        format!(
                            "Interrupted: {} (set {}, state {})",
                            session.session_id, session.save_set, session.state
                        ),
                    ).explained(&hints::health::INTERRUPTED);
                }
                if ui
                    .button("Recover interrupted session")
                    .explained(&hints::health::RECOVER)
                    .clicked()
                {
                    recover = true;
                }
            }
            for session in sessions.iter().take(SESSION_LIST_LIMIT)
            {
                ui.weak(format!(
                    "{}  set={}  state={}{}{}",
                    session.session_id,
                    session.save_set,
                    session.state,
                    session
                        .game.exit_code
                        .map(|code| format!("  exit={code}"))
                        .unwrap_or_default(),
                    session
                        .result_diff
                        .as_ref()
                        .map(|diff| format!(
                            "  +{} ~{} -{} save file(s)",
                            diff.added, diff.changed, diff.removed
                        ))
                        .unwrap_or_default()
                )).explained(hints::health::SESSION.named(&session.session_id));
            }
            if refresh
            {
                self.refresh_save_sessions();
            }
            if create
            {
                self.create_save_set_from_live();
            }
            if let Some(set) = bind
            {
                self.bind_save_set(&set);
            }
            if capture
            {
                self.capture_bound_save_set();
            }
            if unbind
            {
                self.unbind_save_set();
            }
            if recover
            {
                self.request_recover_save_sessions();
            }
            if let Some(name) = load_set
            {
                match read_save_set_index(&self.game_root(), &name)
                {
                    Ok(index) => self.show_save_set_index(index),
                    Err(err) => self.record_error(err),
                }
            }
            if let Some(set) = import_snapshot
            {
                self.import_snapshot_from_ui(&set);
            }
            if let Some((set, revision)) = link_artifact
            {
                self.link_artifact_from_ui(&set, &revision);
            }
            if let Some((set, revision, provider, path)) = unlink_artifact
            {
                self.unlink_artifact_from_ui(&set, &revision, &provider, &path);
            }
            if run_diff
                && let (Some(index), Some(from), Some(to)) = (
                    self.save_panel.detail.as_ref(),
                    self.save_panel.diff_from.as_deref(),
                    self.save_panel.diff_to.as_deref(),
                )
            {
                match diff_save_revisions(&self.game_root(), &index.name, from, to)
                {
                    Ok(diff) => self.save_panel.diff_report = Some(diff),
                    Err(err) => self.record_error(err),
                }
            }
        });
    }
}

impl ManagerWindow
{

    pub(in crate::views) fn show_save_set_index(&mut self, index: SaveSetIndex)
    {
        self.save_panel.diff_from =
            index.revisions.first().map(|revision| revision.id.clone());
        self.save_panel.diff_to = index
            .active
            .clone()
            .or_else(|| index.revisions.last().map(|revision| revision.id.clone()));
        self.save_panel.detail = Some(index);
        self.save_panel.diff_report = None;
        self.last_error = None;
    }
}

/// The selected save-set diff: totals, progress between the two revisions'
/// saves, and the per-root file changes.
pub(in crate::views) fn render_save_set_diff(ui: &mut egui::Ui, diff: &SaveSetDiff)
{
    ui.weak(format!(
        "{} → {}: +{} -{} ~{} ({} unchanged)",
        diff.from,
        diff.to,
        diff.files.added,
        diff.files.removed,
        diff.files.changed,
        diff.files.unchanged
    )).explained(&hints::health::DIFF_TOTAL);
    if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
    {
        let progress = before.facts.progress(&after.facts);
        if !progress.is_empty()
        {
            ui.weak(progress).explained(&hints::health::DIFF_PROGRESS);
        }
    }
    for root in &diff.roots
    {
        for file in &root.added
        {
            ui.label(format!("  + {}", file.path)).explained(hints::health::DIFF_FILE.now("It is only in the second state"));
        }
        for file in &root.removed
        {
            ui.label(format!("  - {}", file.path)).explained(hints::health::DIFF_FILE.now("It is only in the first state"));
        }
        for change in &root.changed
        {
            ui.label(format!("  ~ {}", change.path)).explained(hints::health::DIFF_FILE.now("It is in both, with another content"));
        }
    }
}
