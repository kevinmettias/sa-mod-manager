
impl SanAndreasModUi
{

    /// Show a newly skipped pattern and refresh the list.
    fn show_skip_added(&mut self, profile: &str, pattern: &str)
    {
        self.inputs.skip_pattern.clear();
        self.last_error = None;
        self.status = format!("{profile}: skip {pattern}");
        self.refresh();
    
    }
}

