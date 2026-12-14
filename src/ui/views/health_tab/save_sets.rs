//! Save sets and sessions: snapshots, profile binding, revision diffs, artifact links and interrupted sessions.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{MEDIUM_FIELD_WIDTH, COMPACT_FIELD_WIDTH, SaveSession, read_save_set_index, diff_save_revisions, SaveSetIndex, SaveSetDiff};

pub(in crate::ui::views) const SESSION_LIST_LIMIT: usize = 8;

impl SanAndreasModUi
{

    pub(in crate::ui::views) fn health_save_sets_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.collapsing("Save sets and sessions", |ui| {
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
                    .on_hover_text("Reload save sets, revisions and session history")
                    .clicked()
                {
                    refresh = true;
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.inputs.save.new_set)
                        .hint_text("new save set")
                        .desired_width(MEDIUM_FIELD_WIDTH),
                );
                if ui
                    .button("Create from live")
                    .on_hover_text("Snapshot the current live saves into a new save set")
                    .clicked()
                {
                    create = true;
                }
            });
            match &bound_set
            {
                Some(set) =>
                {
                    ui.weak(format!("{selected_profile} binds {set}"));
                    ui.horizontal(|ui| {
                        if ui
                            .button("Capture live into bound set")
                            .on_hover_text(
                                "Add the current live saves as a new revision of the bound set",
                            )
                            .clicked()
                        {
                            capture = true;
                        }
                        if ui.button("Unbind").clicked()
                        {
                            unbind = true;
                        }
                    });
                }
                None =>
                {
                    ui.weak(format!(
                        "{selected_profile} does not bind a save set"
                    ));
                }
            }
            if sets.is_empty()
            {
                ui.weak("No save sets.");
            }
            for set in &sets
            {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}: {} revision(s), active {}",
                        set.name,
                        set.revisions,
                        set.active.as_deref().unwrap_or("(none)")
                    ));
                    if ui
                        .small_button("Bind")
                        .on_hover_text("Bind this set to the selected profile")
                        .clicked()
                    {
                        bind = Some(set.name.clone());
                    }
                    if ui
                        .small_button("Revisions")
                        .on_hover_text("List revisions and compare two of them")
                        .clicked()
                    {
                        load_set = Some(set.name.clone());
                    }
                });
            }
            if let Some((name, revisions, active)) = &revisions
            {
                ui.separator();
                ui.label(format!("Revisions of {name}"));
                if revisions.is_empty()
                {
                    ui.weak("No revisions.");
                }
                ui.horizontal(|ui| {
                    ui.weak("From / To");
                    ui.weak("revision");
                    ui.label("link artifact as:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.inputs.artifact_provider)
                            .hint_text("provider")
                            .desired_width(COMPACT_FIELD_WIDTH),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.inputs.artifact_format)
                            .hint_text("format")
                            .desired_width(COMPACT_FIELD_WIDTH),
                    );
                    if ui
                        .button("Import snapshot…")
                        .on_hover_text(
                            "Import a directory as a new revision using the provider above \
                             (runtime, emulator, input-lab or xvpe)",
                        )
                        .clicked()
                    {
                        import_snapshot = Some(name.clone());
                    }
                });
                for revision in revisions
                {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.save_panel.diff_from, Some(revision.id.clone()), "");
                        ui.radio_value(&mut self.save_panel.diff_to, Some(revision.id.clone()), "");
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
                                .map(|metadata| format!(
                                    " · {}{}",
                                    metadata
                                        .money
                                        .map(|money| format!("${money} "))
                                        .unwrap_or_default(),
                                    metadata
                                        .missions
                                        .map(|missions| format!("{missions} mission(s)"))
                                        .unwrap_or_default()
                                ))
                                .unwrap_or_default()
                        ));
                        if ui
                            .small_button("Link…")
                            .on_hover_text("Link an external experiment artifact to this revision")
                            .clicked()
                        {
                            link_artifact = Some((name.clone(), revision.id.clone()));
                        }
                        for artifact in &revision.linked_artifacts
                        {
                            if ui
                                .small_button(format!("× {}", artifact.provider))
                                .on_hover_text(format!(
                                    "Unlink {}\n{}",
                                    artifact.path,
                                    artifact.sha256
                                ))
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
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                if ui
                    .add_enabled(
                        self.save_panel.diff_from.is_some() && self.save_panel.diff_to.is_some(),
                        egui::Button::new("Diff selected"),
                    )
                    .on_hover_text("Compare the two selected revisions' save manifests")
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
                .filter(|session| session.state != "finalized")
                .collect();
            if active.is_empty()
            {
                ui.weak("No interrupted save session.");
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
                    );
                }
                if ui
                    .button("Recover interrupted session")
                    .on_hover_text(
                        "Capture the progress made in the game, then restore the pre-session live saves",
                    )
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
                ));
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

impl SanAndreasModUi
{

    pub(in crate::ui::views) fn show_save_set_index(&mut self, index: SaveSetIndex)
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
pub(in crate::ui::views) fn render_save_set_diff(ui: &mut egui::Ui, diff: &SaveSetDiff)
{
    ui.weak(format!(
        "{} → {}: +{} -{} ~{} ({} unchanged)",
        diff.from,
        diff.to,
        diff.files.added,
        diff.files.removed,
        diff.files.changed,
        diff.files.unchanged
    ));
    if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
    {
        ui.weak(format!(
            "money {} → {}, missions {} → {}",
            before
                .money
                .map(|money| format!("${money}"))
                .unwrap_or_else(|| "?".to_string()),
            after
                .money
                .map(|money| format!("${money}"))
                .unwrap_or_else(|| "?".to_string()),
            before
                .missions
                .map(|missions| missions.to_string())
                .unwrap_or_else(|| "?".to_string()),
            after
                .missions
                .map(|missions| missions.to_string())
                .unwrap_or_else(|| "?".to_string())
        ));
    }
    for root in &diff.roots
    {
        for file in &root.added
        {
            ui.label(format!("  + {}", file.path));
        }
        for file in &root.removed
        {
            ui.label(format!("  - {}", file.path));
        }
        for change in &root.changed
        {
            ui.label(format!("  ~ {}", change.path));
        }
    }
}
