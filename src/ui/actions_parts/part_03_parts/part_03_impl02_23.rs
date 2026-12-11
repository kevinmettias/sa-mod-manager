
impl SanAndreasModUi
{

    /// Create a profile already bound to a launch variant (for example `eflc`).
    /// The name comes from the New profile box, or the variant id, with a
    /// numeric suffix when taken. The variant is also selected for this session.
    pub(super) fn create_profile_for_variant(&mut self, variant_id: &str)
    {
        let requested = {
            let typed = self.inputs.profiles.new.trim();
            if typed.is_empty()
            {
                variant_id.to_string()
            }
            else
            {
                typed.to_string()
            }
        };
        let base = safe_profile_name(&requested).name;
        let mut name = base.clone();
        let mut suffix = FIRST_SUFFIX;
        while self
            .state
            .profiles
            .iter()
            .any(|existing| existing == &name)
        {
            name = format!("{base}-{suffix}");
            suffix += 1;
        }
        let game_root = self.game_root();
        let result = create_profile(&game_root, &name).and_then(|()| {
            set_profile_variant(&game_root, &name, Some(variant_id.to_string()))
        });
        match result
        {
            Ok(())=> self.show_profile_created(name, variant_id),
            Err(err) => self.record_error(err),
        }
    }
}

