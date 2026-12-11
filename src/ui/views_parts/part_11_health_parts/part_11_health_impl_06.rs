
impl SanAndreasModUi
{

    fn show_save_set_index(&mut self, index: SaveSetIndex)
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

