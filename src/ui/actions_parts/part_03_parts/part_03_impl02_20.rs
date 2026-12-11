
impl SanAndreasModUi
{

    /// Keep one keyed line from a losing provider as a profile patch: the
    /// Conflicts tab's per-line action beneath the inline preview, so a single
    /// setting can be chosen without taking the mod's whole file.
    pub(super) fn keep_conflict_line(
        &mut self,
        target: &str,
        line_text: &str,
        section: Option<&str>,
    )
    {
        let Some((key, value)) = key_value_of_line(line_text) else {
            self.status = format!(
                "no key/value setting in `{line_text}`; use `explain --patch-template` for this file"
            );
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let document = single_value_patch_document(target, &key, &value, section);
        match merge_patch_document(&game_root, &profile, &document, PatchMerge::Merge)
        {
            Ok(_)=> self.show_patch_kept(&profile, target, &key, section),
            Err(err) => self.record_error(err),
        }
    }
}

