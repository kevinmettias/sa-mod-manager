
impl SanAndreasModUi
{

    pub(super) fn selected_profile_save_set(&self) -> Option<String>
    {
        return self
            .state
            .selected_profile
            .as_ref()
            .and_then(profile_save_set);
    }
}

