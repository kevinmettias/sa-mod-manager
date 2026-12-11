
impl SanAndreasModUi
{

    /// Show a newly ignored pattern and refresh the list.
    fn show_ignore_added(&mut self, profile: &str, pattern: &str)
    {
        self.inputs.ignore_pattern.clear();
        self.last_error = None;
        self.status = format!("{profile}: ignore {pattern}");
        self.refresh();
    
    }
}

