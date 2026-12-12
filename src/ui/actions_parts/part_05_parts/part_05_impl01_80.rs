
impl SanAndreasModUi
{

    /// Launch the profile natively (journaled materialize + run) inside a
    /// managed save session. The Saves picker selects the set; native stays
    /// shared when no set is selected.
    pub(super) fn try_request_native_managed_launch(
        &mut self,
        ctx: &egui::Context,
        save_set: String,
    ) -> bool
    {
        if self.launch.managed.is_some()
        {
            self.status = "a managed launch is already running".to_string();
            return true;
        }
        if !is_save_set_present(&self.game_root(), &save_set)
        {
            self.record_error(AppError::Usage(format!(
                "save set `{save_set}` no longer exists"
            )));
            return true;
        }
        let profile = self.selected_profile.clone();
        let (roots, adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return true;
            }
        };
        let variant = self.inputs.variant.trim();
        let variant = if variant.is_empty()
        {
            None
        }
        else
        {
            Some(variant.to_string())
        };
        let native = NativeLaunchSettings {
            activate: self.profile_panel.activate,
            force: self.force_preflight,
            variant,
        };
        return self.try_queue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                backend: ManagedBackend::Native,
                native: Some(native),
            },
                    },
                );
    }
}

