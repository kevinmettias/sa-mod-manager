
impl SanAndreasModUi
{

    /// Summarize the baseline difference, listing the first changed and missing paths.
    fn show_baseline_diff(&mut self, diff: &BaselineDiff)
    {
        self.last_error = None;
        let mut text = format!(
            "baseline: {} unchanged, {} changed, {} missing",
            diff.unchanged,
            diff.changed.len(),
            diff.missing.len()
        );
        for path in diff.changed.iter().take(PATH_LIST_LIMIT)
        {
            text.push_str(&format!("\nchanged {path}"));
        }
        for path in diff.missing.iter().take(PATH_LIST_LIMIT)
        {
            text.push_str(&format!("\nmissing {path}"));
        }
        self.summaries.baseline = Some(text);
    
    }
}

