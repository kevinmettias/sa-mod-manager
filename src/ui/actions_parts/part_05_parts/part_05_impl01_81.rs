
impl SanAndreasModUi
{

    /// Resolve a first-use vault choice and start the managed launch.
    /// `VaultStart::InheritLive` captures the current live saves as revision 1;
    /// otherwise the vault starts empty.
    pub(super) fn resolve_vault_choice(
        &mut self,
        ctx: &egui::Context,
        start: VaultStart,
    )
    {
        let inherit_live = start.is_inheriting_live();
        let Some(choice) = self.pending_vault_choice.take() else {
            return;
        };
        let game_root = self.game_root();
        let created = {
            let sources: Vec<SaveRootSource<'_>> = choice
                .roots
                .iter()
                .map(|(label, path)| SaveRootSource {
                    label: label.as_str(),
                    path: path.as_path(),
                })
                .collect();
            let source = if inherit_live
            {
                NewSaveSetSource::Live(&sources)
            }
            else
            {
                NewSaveSetSource::Empty(&sources)
            };
            create_save_set(
                &game_root,
                &choice.save_set,
                Some("Default vault for environment launches"),
                source,
            )
        };
        if let Err(err) = created
        {
            self.record_error(err);
            return;
        }
        if let Err(err) =
            set_profile_save_set(&game_root, &choice.profile, Some(&choice.save_set))
        {
            self.record_error(err);
            return;
        }
        self.status = format!(
            "created and bound save vault {} ({})",
            choice.save_set,
            if inherit_live { "inherited the live saves" } else { "started empty" }
        );
        match choice.backend
        {
            VaultBackend::Environment =>
            {
                self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile: choice.profile,
                        save_set: choice.save_set,
                        adapter: choice.adapter,
                        roots: choice.roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
            }
            VaultBackend::Vfs => self.start_vfs_launch(ctx),
        }
    }
}

