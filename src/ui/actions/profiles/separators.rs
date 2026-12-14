//! The separators that divide a profile's mod list: add, remove, rename, move, collapse and persist them.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{unix_now, Separator, state_directory, write_separators};

impl SanAndreasModUi
{

    /// Add a separator at the given display slot (0 = top of the list).
    pub(in crate::ui) fn add_separator(&mut self, position: usize)
    {
        let id = format!("sep-{}-{}", std::process::id(), unix_now());
        self.separators.push(Separator {
            id: id.clone(),
            name: "New separator".to_string(),
            position,
        });
        self.separators.sort_by_key(|separator| separator.position);
        self.persist_separators();
        // Drop straight into rename so the placeholder name can be replaced.
        self.separator_edit = Some((id, "New separator".to_string()));
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn remove_separator(&mut self, id: &str)
    {
        self.separators.retain(|separator| separator.id != id);
        self.collapsed_separators.remove(id);
        if self
            .separator_edit
            .as_ref()
            .is_some_and(|(edit_id, _)| edit_id == id)
        {
            self.separator_edit = None;
        }
        self.persist_separators();
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn rename_separator(&mut self, id: &str, name: String)
    {
        if let Some(separator) = self.separators.iter_mut().find(|sep| sep.id == id)
        {
            separator.name = name;
        }
        self.separator_edit = None;
        self.persist_separators();
    }
}

impl SanAndreasModUi
{

    /// Move a separator to a new display slot, clamped to the list length.
    pub(in crate::ui) fn move_separator(&mut self, id: &str, position: usize)
    {
        if let Some(separator) = self.separators.iter_mut().find(|sep| sep.id == id)
        {
            separator.position = position;
        }
        self.separators.sort_by_key(|separator| separator.position);
        self.persist_separators();
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn toggle_separator_collapsed(&mut self, id: &str)
    {
        if !self.collapsed_separators.insert(id.to_string())
        {
            self.collapsed_separators.remove(id);
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui::actions) fn persist_separators(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        let profile = self.selected_profile.to_owned();
        if let Err(err) = write_separators(&state_root, &profile, &self.separators)
        {
            self.record_error(err);
        }
    }
}
