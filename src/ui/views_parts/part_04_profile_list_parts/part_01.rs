const GRIP_W: f32 = 18.0;
const ON_W: f32 = 26.0;
const PRIO_W: f32 = 52.0;
const MOVE_W: f32 = 54.0;
const SUBSYS_W: f32 = 78.0;
const FLAGS_W: f32 = 170.0;
const MAX_CHIPS: usize = 4;
include!("part_04_profile_list_impl_01.rs");
include!("part_04_profile_list_impl_02.rs");

fn profile_table_header(ui: &mut egui::Ui, name_w: f32)
{
    ui.horizontal(|ui| {
        table_cell(ui, GRIP_W, |_ui| {});
        table_cell(ui, ON_W, |ui| {
            ui.strong("On");
        });
        table_cell(ui, PRIO_W, |ui| {
            ui.strong("#").on_hover_text("Load-order priority");
        });
        table_cell(ui, MOVE_W, |_ui| {});
        table_cell(ui, MOD_THUMBNAIL_W, |_ui| {});
        table_cell(ui, name_w, |ui| {
            ui.strong("Mod");
        });
        table_cell(ui, SUBSYS_W, |ui| {
            ui.strong("Subsys").on_hover_text("ModLoader / CLEO / ASI");
        });
        table_cell(ui, FLAGS_W, |ui| {
            ui.strong("Flags");
        });
        ui.strong("Actions");
    });
}

struct SeparatorOutcome
{
    collapse: Option<String>,
    start_edit: Option<String>,
    rename: Option<(String, String)>,
    remove: Option<String>,
    movement: Option<(String, usize)>,
}

/// The collapse/edit state one separator slot renders against.
struct SeparatorSlots<'a>
{
    collapsed: &'a BTreeSet<String>,
    sep_edit: &'a mut Option<(String, String)>,
    entries_len: usize,
}

fn render_separator_slot(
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
            outcome.movement = Some((sep.id.clone(), (sep.position + 1).min(entries_len)));
        }
        None =>
        {}
    }

    return outcome;
}
