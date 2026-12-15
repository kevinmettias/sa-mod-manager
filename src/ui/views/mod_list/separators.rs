//! Separator (group divider) rows: header, rename, collapse and the rows a collapsed group hides.

use eframe::egui;
use super::{BTreeSet, Separator};

pub(in crate::ui::views) const SEPARATOR_EDIT_WIDTH: f32 = 220.0;

/// The deferred separator effects one rendered slot can request.
pub(in crate::ui::views) struct SeparatorOutcomeSinks<'a>
{
    pub(in crate::ui::views) collapse: &'a mut Option<String>,
    pub(in crate::ui::views) start_edit: &'a mut Option<String>,
    pub(in crate::ui::views) rename: &'a mut Option<(String, String)>,
    pub(in crate::ui::views) remove: &'a mut Option<String>,
    pub(in crate::ui::views) movement: &'a mut Option<(String, usize)>,
}

/// Fold one slot's outcome into the effects applied after the list is drawn.
pub(in crate::ui::views) fn apply_separator_outcome(outcome: SeparatorOutcome, sinks: SeparatorOutcomeSinks<'_>)
{
    if let Some(value) = outcome.collapse
    {
        *sinks.collapse = Some(value);
    }
    if let Some(value) = outcome.start_edit
    {
        *sinks.start_edit = Some(value);
    }
    if let Some(value) = outcome.rename
    {
        *sinks.rename = Some(value);
    }
    if let Some(value) = outcome.remove
    {
        *sinks.remove = Some(value);
    }
    if let Some(value) = outcome.movement
    {
        *sinks.movement = Some(value);
    }
}

pub(in crate::ui::views) struct SeparatorOutcome
{
    pub(in crate::ui::views) collapse: Option<String>,
    pub(in crate::ui::views) start_edit: Option<String>,
    pub(in crate::ui::views) rename: Option<(String, String)>,
    pub(in crate::ui::views) remove: Option<String>,
    pub(in crate::ui::views) movement: Option<(String, usize)>,
}

/// The collapse/edit state one separator slot renders against.
pub(in crate::ui::views) struct SeparatorSlots<'a>
{
    pub(in crate::ui::views) collapsed: &'a BTreeSet<String>,
    pub(in crate::ui::views) sep_edit: &'a mut Option<(String, String)>,
    pub(in crate::ui::views) entries_len: usize,
}

pub(in crate::ui::views) fn render_separator_slot(
    ui: &mut egui::Ui,
    sep: &Separator,
    slots: SeparatorSlots<'_>,
) -> SeparatorOutcome
{
    let SeparatorSlots {
        collapsed,
        sep_edit,
        entries_len,
    } = slots;
    let editing = sep_edit.as_ref().is_some_and(|(id, _)| *id == sep.id);
    let mut buf = sep_edit
        .as_ref()
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    let action = separator_header(
        ui,
        sep,
        SeparatorHeaderState {
            collapsed: collapsed.contains(&sep.id),
            editing,
            buf: &mut buf,
        },
    );
    let edit_state = SeparatorEditState::from_editing(editing);
    update_separator_edit_buffer(edit_state, sep_edit.as_mut(), &buf);
    let mut outcome = SeparatorOutcome {
        collapse: None,
        start_edit: None,
        rename: None,
        remove: None,
        movement: None,
    };
    match action
    {
        Some(SeparatorAction::ToggleCollapse) => outcome.collapse = Some(sep.id.clone()),
        Some(SeparatorAction::StartEdit) => outcome.start_edit = Some(sep.id.clone()),
        Some(SeparatorAction::Commit) => outcome.rename = Some((sep.id.clone(), buf)),
        Some(SeparatorAction::Remove) => outcome.remove = Some(sep.id.clone()),
        Some(SeparatorAction::MoveUp) =>
        {
            outcome.movement = Some((sep.id.clone(), sep.position.saturating_sub(1)));
        }
        Some(SeparatorAction::MoveDown) =>
        {
            outcome.movement = Some((sep.id.clone(), sep.position.saturating_add(1).min(entries_len)));
        }
        None =>
        {}
    }

    return outcome;
}

/// An action a separator header row can request.
#[derive(Clone, Copy)]
pub(in crate::ui::views) enum SeparatorAction
{
    ToggleCollapse,
    StartEdit,
    Commit,
    Remove,
    MoveUp,
    MoveDown,
}

/// Render one separator (group divider) row: collapse toggle, name or rename
/// field, and move/remove controls. Returns the action the user requested.
pub(in crate::ui::views) struct SeparatorHeaderState<'a>
{
    pub(in crate::ui::views) collapsed: bool,
    pub(in crate::ui::views) editing: bool,
    pub(in crate::ui::views) buf: &'a mut String,
}

pub(in crate::ui::views) enum SeparatorEditState
{
    Editing,
    Idle,
}

impl SeparatorEditState
{
    pub(in crate::ui::views) fn from_editing(editing: bool) -> Self
    {
        return if editing
        {
            Self::Editing
        }
        else
        {
            Self::Idle
        };
    }
}

pub(in crate::ui::views) fn update_separator_edit_buffer(state: SeparatorEditState, current: Option<&mut (String, String)>, buf: &str)
{
    if matches!(state, SeparatorEditState::Idle)
    {
        return;
    }
    let Some((_, name)) = current else {
        return;
    };
    *name = buf.to_string();
}

pub(in crate::ui::views) fn separator_header(
    ui: &mut egui::Ui,
    separator: &Separator,
    state: SeparatorHeaderState<'_>,
) -> Option<SeparatorAction>
{
    let mut action = None;
    ui.horizontal(|ui| {
        if ui
            .small_button(if state.collapsed { "▶" } else { "▼" })
            .on_hover_text("Collapse or expand this section")
            .clicked()
        {
            action = Some(SeparatorAction::ToggleCollapse);
        }
        if state.editing
        {
            let response =
                ui.add(egui::TextEdit::singleline(state.buf).desired_width(SEPARATOR_EDIT_WIDTH));
            let committed_with_enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let save_clicked = ui.small_button("✔").on_hover_text("Save name").clicked();
            if save_clicked || committed_with_enter
            {
                action = Some(SeparatorAction::Commit);
            }
        }
        else
        {
            ui.strong(format!("═══  {}  ═══", separator.name));
            if ui.small_button("✎").on_hover_text("Rename").clicked()
            {
                action = Some(SeparatorAction::StartEdit);
            }
        }
        if ui
            .small_button("▲")
            .on_hover_text("Move divider up")
            .clicked()
        {
            action = Some(SeparatorAction::MoveUp);
        }
        if ui
            .small_button("▼")
            .on_hover_text("Move divider down")
            .clicked()
        {
            action = Some(SeparatorAction::MoveDown);
        }
        if ui
            .small_button("✕")
            .on_hover_text("Remove divider")
            .clicked()
        {
            action = Some(SeparatorAction::Remove);
        }
    });
    return action;
}

/// The set of mod display indices hidden inside a collapsed separator section
/// (from the separator's slot up to the next separator, or the end).
pub(in crate::ui::views) fn collapsed_hidden_indices(
    separators: &[Separator],
    collapsed: &std::collections::BTreeSet<String>,
    count: usize,
) -> std::collections::BTreeSet<usize>
{
    let mut positions: Vec<usize> = separators.iter().map(|sep| sep.position).collect();
    positions.sort_unstable();
    let mut hidden = std::collections::BTreeSet::new();
    for separator in separators
    {
        if collapsed.contains(&separator.id)
        {
            let start = separator.position.min(count);
            let end = positions
                .iter()
                .copied()
                .find(|&position| position > separator.position)
                .unwrap_or(count)
                .min(count);
            for index in start..end
            {
                hidden.insert(index);
            }
        }
    }
    return hidden;
}
