
impl SanAndreasModUi
{

    /// Store a loaded preset diff for the remix form and report its size.
    fn preset_diff_loaded(&mut self, difference: PresetProfileDifference)
    {
        let count = difference.differences.len();
        let target = difference.target.clone();
        self.preset_diff = Some(difference);
        self.last_error = None;
        self.status = format!(
            "{}: {count} differing setting(s) in {target}",
            self.selected_profile
        );
    }
}

