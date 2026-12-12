
impl SanAndreasModUi
{

    /// Run preflight for a resolved set and start the managed launch, or queue
    /// the external-change confirmation first.
    fn try_queue_managed_launch(
        &mut self,
        ctx: &egui::Context,
        plan: ManagedLaunchPlan,
    ) -> bool
    {
        let ManagedLaunchPlan {
            profile,
            save_set,
            adapter,
            roots,
            target,
        } = plan;
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        let preflight = preflight_save_session(SessionPreflight {
        game_root: &self.game_root(),
        save_set: &save_set,
        revision: None,
        roots: &sources,
        profile: Some(&profile),
    });
        drop(sources);
        let preflight = match preflight
        {
            Ok(preflight) => preflight,
            Err(err) =>
            {
                self.record_error(err);
                return true;
            }
        };
        if preflight.cloud_sync && !self.allow_cloud
        {
            self.status = "the save root is cloud-synced; tick \"Allow a cloud-synced save \
                           root for this launch\" or use `environment launch --allow-cloud`."
                .to_string();
            return true;
        }
        let request = ManagedLaunchRequest {
            backend: target.backend,
            native: target.native,
            profile,
            save_set,
            adapter,
            roots,
            accept_external: false,
            allow_cloud: self.allow_cloud,
            external_changes: preflight.external_changes,
            warnings: preflight.warnings,
        };
        if request.external_changes.is_empty()
        {
            self.start_managed_launch(ctx, request);
        }
        else
        {
            self.launch.pending_managed = Some(request);
        }
        return true;
    }
}

