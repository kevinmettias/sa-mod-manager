
impl SanAndreasModUi
{

    /// Surface a profile-name normalization note in the status bar, but only on a
    /// successful action so it never masks an error banner.
    fn note_name_normalization(&mut self, note: Option<String>)
    {
        if let (Some(note), None) = (note, &self.last_error)
        {
            self.status = format!("{}; {note}", self.status);
        }
    }
}

