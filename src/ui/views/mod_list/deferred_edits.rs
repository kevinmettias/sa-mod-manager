//! Edits the order list collects while drawing and applies once the rows are drawn.

use crate::ui::actions::ContentFocus;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::ProfileModActivation;

pub(in crate::ui::views) struct SeparatorActions
{
    pub(in crate::ui::views) edit: Option<(String, String)>,
    pub(in crate::ui::views) start_edit: Option<String>,
    pub(in crate::ui::views) collapse: Option<String>,
    pub(in crate::ui::views) rename: Option<(String, String)>,
    pub(in crate::ui::views) movement: Option<(String, usize)>,
    pub(in crate::ui::views) remove: Option<String>,
}

pub(in crate::ui::views) struct ProfileOrderListActions
{
    pub(in crate::ui::views) activation: Option<(String, bool)>,
    pub(in crate::ui::views) reorder: Option<Vec<String>>,
    pub(in crate::ui::views) pending_removal: Option<String>,
    pub(in crate::ui::views) focus: Option<(String, bool)>,
    pub(in crate::ui::views) details: Option<String>,
    pub(in crate::ui::views) separator: SeparatorActions,
}

impl SanAndreasModUi
{
    pub(in crate::ui::views) fn apply_profile_order_list_actions(&mut self, actions: ProfileOrderListActions)
    {
        if let Some((mod_id, enabled)) = actions.activation
        {
            let activation = if enabled {
                ProfileModActivation::Enabled
            } else {
                ProfileModActivation::Disabled
            };
            self.set_mod_activation(&mod_id, activation);
        }
        if let Some(ordered_ids) = actions.reorder
        {
            self.reorder_profile_mods(ordered_ids);
        }
        if let Some(mod_id) = actions.pending_removal
        {
            self.request_remove_mod(&mod_id);
        }
        if let Some((mod_id, conflicts_only)) = actions.focus
        {
            let focus = if conflicts_only {
                ContentFocus::ConflictsOnly
            } else {
                ContentFocus::AllFiles
            };
            self.focus_mod_in_content(&mod_id, focus);
        }
        if let Some(mod_id) = actions.details
        {
            self.open_mod_details(&mod_id);
        }
        self.separator_edit = actions.separator.edit;
        if let Some(id) = actions.separator.start_edit
        {
            let name = self
                .separators
                .iter()
                .find(|sep| sep.id == id)
                .map(|sep| sep.name.clone())
                .unwrap_or_default();
            self.separator_edit = Some((id, name));
        }
        if let Some(id) = actions.separator.collapse
        {
            self.toggle_separator_collapsed(&id);
        }
        if let Some((id, name)) = actions.separator.rename
        {
            self.rename_separator(&id, name);
        }
        if let Some((id, position)) = actions.separator.movement
        {
            self.move_separator(&id, position);
        }
        if let Some(id) = actions.separator.remove
        {
            self.remove_separator(&id);
        }
    }
}
