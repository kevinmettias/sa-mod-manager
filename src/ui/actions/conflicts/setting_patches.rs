//! Profile setting patches: adding one from the editor, keeping a losing mod's values or one line, and removing a target's patches.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{add_profile_patch, AddProfilePatch, explain_target_with_diff, DifferenceDetail, losing_differences_for_mod, patch_template_for_target, merge_patch_document, PatchMerge, key_value_of_line, single_value_patch_document, clear_profile_patches};

impl SanAndreasModUi
{

    /// Show the kept setting patch and refresh the editor.
    pub(in crate::ui::actions) fn show_patch_kept(&mut self, profile: &str, target: &str, key: &str, section: Option<&str>)
    {
        self.last_error = None;
        let scope = section
            .map(|section| format!("[{section}] {key}"))
            .unwrap_or_else(|| key.to_string());
        self.status = format!("{profile}: kept `{scope}` in {target}");
        self.refresh();

    }
}

impl SanAndreasModUi
{

    /// Append one patch operation from the editor fields. Same validation as
    /// the CLI: `add_profile_patch` parses the operation before saving it.
    pub(in crate::ui) fn add_profile_patch_from_inputs(&mut self)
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

impl SanAndreasModUi
{

    pub(in crate::ui::actions) fn profile_patch_added(&mut self, profile: &str, operation: &str, target: &str)
    {
        self.inputs.patch.match_text.clear();
        self.inputs.patch.line.clear();
        self.inputs.patch.key.clear();
        self.inputs.patch.value.clear();
        self.inputs.patch.section.clear();
        self.last_error = None;
        self.status = format!("{profile}: added {operation} patch for {target}");
        self.refresh();
    }
}

impl SanAndreasModUi
{

    /// Keep this mod's differing values for one conflicted file: build the same
    /// patch template `explain --patch-template` prints, restricted to this
    /// mod's losing lines, and merge it into the profile.
    pub(in crate::ui) fn keep_conflict_values(&mut self, mod_id: &str, target: &str)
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

impl SanAndreasModUi
{

    /// Load the lines this mod loses in one conflicted file for the Conflicts
    /// tab's inline preview. The tab renders every frame; this disk work runs
    /// once per request and is stored on the open details window.
    pub(in crate::ui) fn load_conflict_values(&mut self, mod_id: &str, target: &str)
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

impl SanAndreasModUi
{

    /// Keep one keyed line from a losing provider as a profile patch: the
    /// Conflicts tab's per-line action beneath the inline preview, so a single
    /// setting can be chosen without taking the mod's whole file.
    pub(in crate::ui) fn keep_conflict_line(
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

impl SanAndreasModUi
{

    /// Remove every patch operation for one target (the target stays in the
    /// editor so another operation can be added to it).
    pub(in crate::ui) fn remove_profile_patches_for_target(&mut self, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_profile_patches(&game_root, &profile, Some(target))
        {
            Ok(removed) => self.profile_patches_removed(&profile, target, removed),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui::actions) fn profile_patches_removed(&mut self, profile: &str, target: &str, removed: usize)
    {
        self.inputs.patch.target = target.to_string();
        self.last_error = None;
        self.status = format!("{profile}: removed {removed} patch op(s) for {target}");
        self.refresh();
    }
}
