
impl SanAndreasModUi
{

    /// Show a restored trash batch.
    fn show_trash_restored(&mut self, restored: usize)
    {
        self.last_error = None;
        self.status = format!("restored {restored} item(s) from trash");
        self.refresh();
        self.refresh_trash();
    
    }
}

