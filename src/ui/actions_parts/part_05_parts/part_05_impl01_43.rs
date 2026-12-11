
impl SanAndreasModUi
{

    /// Show the profile created from installed state.
    fn show_adopted_profile(&mut self, result: &AdoptApply)
    {
        self.last_error = None;
        self.inputs.profiles.adopt = result.profile.clone();
        self.status = format!(
            "adopted {} folder(s) into profile {} ({} local package(s), {} already present)",
            result.matched + result.local,
            result.profile,
            result.local,
            result.skipped_existing
        );
        self.selected_profile = result.profile.clone();
        self.refresh();
    
    }
}

