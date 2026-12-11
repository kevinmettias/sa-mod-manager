
impl SanAndreasModUi
{

    /// Show the safe doctor fixes that were applied.
    fn show_doctor_fixes(&mut self, profile: &str, notes: Vec<String>)
    {
        self.last_error = None;
        self.status = if notes.is_empty() {
            "no safe doctor fixes were needed".to_string()
        } else {
            format!("fixed {}: {}", profile, notes.join("; "))
        };
        self.refresh();
        self.refresh_doctor();
    
    }
}

