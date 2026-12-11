
impl SanAndreasModUi
{

    pub(super) fn rename_separator(&mut self, id: &str, name: String)
    {
        if let Some(separator) = self.separators.iter_mut().find(|sep| sep.id == id)
        {
            separator.name = name;
        }
        self.separator_edit = None;
        self.persist_separators();
    }
}

