
impl SanAndreasModUi
{

    /// Show the kept setting patch and refresh the editor.
    fn show_patch_kept(&mut self, profile: &str, target: &str, key: &str, section: Option<&str>)
    {
        self.last_error = None;
        let scope = section
            .map(|section| format!("[{section}] {key}"))
            .unwrap_or_else(|| key.to_string());
        self.status = format!("{profile}: kept `{scope}` in {target}");
        self.refresh();
    
    }
}

