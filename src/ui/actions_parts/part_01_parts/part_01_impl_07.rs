
impl SanAndreasModUi
{

    pub(super) fn remove_separator(&mut self, id: &str)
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

