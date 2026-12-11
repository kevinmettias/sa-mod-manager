
impl SanAndreasModUi
{

    /// Append one patch operation from the editor fields. Same validation as
    /// the CLI: `add_profile_patch` parses the operation before saving it.
    pub(super) fn add_profile_patch_from_inputs(&mut self)
    {
        let target = self.inputs.patch.target.trim().to_string();
        if target.is_empty()
        {
            self.status = "enter a target path for the patch".to_string();
            return;
        }
        let non_empty = |value: &str| {
            let trimmed = value.trim();
            return if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        };
        let operation = self.inputs.patch.operation.clone();
        let match_text = non_empty(&self.inputs.patch.match_text);
        let line = non_empty(&self.inputs.patch.line);
        let key = non_empty(&self.inputs.patch.key);
        let value = non_empty(&self.inputs.patch.value);
        let section = non_empty(&self.inputs.patch.section);
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match add_profile_patch(AddProfilePatch {
            game_root: &game_root,
            profile_name: &profile,
            target: &target,
            operation: &operation,
            match_text: match_text.as_deref(),
            line: line.as_deref(),
            key: key.as_deref(),
            value: value.as_deref(),
            section: section.as_deref(),
        })
        {
            Ok(()) => self.profile_patch_added(&profile, &operation, &target),
            Err(err) => self.record_error(err),
        }
    }
}

