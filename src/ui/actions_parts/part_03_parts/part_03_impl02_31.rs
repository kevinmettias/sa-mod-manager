
impl SanAndreasModUi
{

    /// Show the run-GC result and refresh the library and trash views.
    fn show_collected_runs(&mut self, report: &GcReport)
    {
        self.last_error = None;
        self.status = format!("collect: {}", report.summary());
        self.refresh();
        self.refresh_trash();
    
    }
}

