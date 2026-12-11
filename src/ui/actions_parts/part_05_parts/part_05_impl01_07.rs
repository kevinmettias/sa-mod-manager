
impl SanAndreasModUi
{

    /// Show a save snapshot imported from the Health tab.
    fn show_save_revision_imported(&mut self, provider: &str, set: &str, revision: &SaveSetRevision)
    {
        self.status = format!(
            "imported {provider} snapshot as revision {} ({} file(s))",
            revision.id, revision.file_count
        );
        self.last_error = None;
        self.save_panel.diff_report = None;
        if let Ok(index) = read_save_set_index(&self.game_root(), set)
        {
            self.save_panel.detail = Some(index);
        }
    
    }
}

