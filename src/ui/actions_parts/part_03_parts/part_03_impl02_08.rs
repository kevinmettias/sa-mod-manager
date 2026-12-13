
impl SanAndreasModUi
{

    /// Load the lines this mod loses in one conflicted file for the Conflicts
    /// tab's inline preview. The tab renders every frame; this disk work runs
    /// once per request and is stored on the open details window.
    pub(super) fn load_conflict_values(&mut self, mod_id: &str, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let explanation = match explain_target_with_diff(&game_root, &profile, target, DifferenceDetail::Include)
        {
            Ok(explanation) => explanation,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        if let Some(details) = self.mod_info.as_mut()
        {
            let differences = losing_differences_for_mod(&explanation, mod_id, target);
            details.conflict_preview = Some((target.to_string(), differences));
        }
    }
}

