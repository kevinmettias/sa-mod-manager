
impl SanAndreasModUi
{

    /// Move a separator to a new display slot, clamped to the list length.
    pub(super) fn move_separator(&mut self, id: &str, position: usize)
    {
        if let Some(separator) = self.separators.iter_mut().find(|sep| sep.id == id)
        {
            separator.position = position;
        }
        self.separators.sort_by_key(|separator| separator.position);
        self.persist_separators();
    }
}

