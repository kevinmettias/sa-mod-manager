
impl SanAndreasModUi
{

    /// Keep this mod's differing values for one conflicted file: build the same
    /// patch template `explain --patch-template` prints, restricted to this
    /// mod's losing lines, and merge it into the profile.
    pub(super) fn keep_conflict_values(&mut self, mod_id: &str, target: &str)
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
        let differences = losing_differences_for_mod(&explanation, mod_id, target);
        if differences.is_empty()
        {
            self.status = format!("{mod_id} has no differing values in {target}");
            return;
        }
        let document = patch_template_for_target(target, &differences);
        let operations = document
            .get("patches")
            .and_then(|patches| patches.get(target))
            .and_then(serde_json::Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        if operations == 0
        {
            self.status = format!(
                "{mod_id} has no keyed value to keep in {target} (identical copy or non-keyed lines only)"
            );
            return;
        }
        match merge_patch_document(&game_root, &profile, &document, PatchMerge::Merge)
        {
            Ok(_) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: kept {operations} value(s) from {mod_id} in {target}");
                self.refresh();
            }
            Err(err) => self.record_error(err),
        }
    }
}

