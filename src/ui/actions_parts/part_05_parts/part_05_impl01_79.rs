
impl SanAndreasModUi
{

    /// Launch the isolated environment with a managed save session. The
    /// profile's bound set wins; otherwise the first-use default vault is
    /// created from the live saves once and bound, so environment launches are
    /// vaulted by default. Returns false when no save root resolves and there is
    /// no binding, so the caller can fall back to an unmanaged launch.
    /// External changes are confirmed first; cloud paths are refused in the UI
    /// (the CLI has an explicit override).
    pub(super) fn try_request_managed_environment_launch(
        &mut self,
        ctx: &egui::Context,
    ) -> bool
    {
        if self.launch.managed.is_some()
        {
            self.status = "a managed environment launch is already running".to_string();
            return true;
        }
        let profile = self.selected_profile.clone();
        let (roots, adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                if self.selected_profile_save_set().is_some()
                {
                    self.record_error(err);
                    return true;
                }
                self.status = format!(
                    "no save root to manage ({err}); launching the environment without a \
                     managed save session"
                );
                return false;
            }
        };
        match self.save_panel.launch.clone()
        {
            LaunchSaveSet::Shared =>
            {
                self.status =
                    "launching the environment with the live saves unmanaged".to_string();
                return false;
            }
            LaunchSaveSet::Named(save_set) =>
            {
                if !is_save_set_present(&self.game_root(), &save_set)
                {
                    self.record_error(AppError::Usage(format!(
                        "save set `{save_set}` no longer exists"
                    )));
                    return true;
                }
                return self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
            }
            LaunchSaveSet::Default => {}
        }
        if let Some(save_set) = self.selected_profile_save_set()
        {
            return self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
        }
        // First use of the default vault: honor it only if it already exists;
        // otherwise ask whether to inherit the live saves once or start empty.
        let vault = default_vault_name(&profile);
        if is_save_set_present(&self.game_root(), &vault)
        {
            if let Err(err) =
                set_profile_save_set(&self.game_root(), &profile, Some(&vault))
            {
                self.record_error(err);
                return true;
            }
            return self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set: vault,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
        }
        self.pending_vault_choice = Some(PendingVaultChoice {
            profile,
            save_set: vault,
            adapter,
            roots,
            backend: VaultBackend::Environment,
        });
        self.status = "choose how to initialize this profile's save vault".to_string();
        return true;
    }
}

