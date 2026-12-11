
impl SanAndreasModUi
{

    pub(super) fn toggle_separator_collapsed(&mut self, id: &str)
    {
        if !self.collapsed_separators.insert(id.to_string())
        {
            self.collapsed_separators.remove(id);
        }
    }
}

