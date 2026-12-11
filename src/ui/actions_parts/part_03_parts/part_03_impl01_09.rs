
impl SanAndreasModUi
{

    /// Show the removed mod and refresh the library and trash views.
    fn show_mod_removal(&mut self, removal: ModRemoval)
    {
        self.last_error = None;
        self.status = format!(
            "removed {}{}",
            removal.id,
            if removal.trash_batches.is_empty() {
                String::new()
            } else {
                " (restorable from trash)".to_string()
            }
        );
        self.refresh();
        self.refresh_trash();
    
    }
}

