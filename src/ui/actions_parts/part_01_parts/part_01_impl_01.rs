
impl SanAndreasModUi
{

    /// Open the per-mod info window (MO2's Mod Info dialog). Gathers the mod's
    /// file list and any readme text once, up front; conflicts and roots are read
    /// live while the window is shown.
    pub(super) fn open_mod_details(&mut self, mod_id: &str)
    {
        let Some(item) = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == mod_id)
            .cloned()
        else {
            self.record_error(AppError::Usage(format!(
                "mod `{mod_id}` is not in the library"
            )));
            return;
        };
        let source_root = item
            .config
            .source_root
            .clone()
            .filter(|path| path.is_dir())
            .or_else(|| {
                item.config
                    .package
                    .is_dir()
                    .then(|| item.config.package.clone())
            });
        let files_and_readmes = source_root
            .as_deref()
            .map(mod_details_files_and_readmes)
            .unwrap_or_else(ModDetailsFilesAndReadmes::default);
        let files = files_and_readmes.files;
        let readmes = files_and_readmes.readmes;
        let note_edit = self
            .mod_meta
            .get(mod_id)
            .map(|meta| meta.note.clone())
            .unwrap_or_default();
        let manual_step_peers = manual_step_peer_map(self);
        let compose_targets = list_profile_assets(
            &self.game_root(),
            &self.selected_profile,
            AssetFilter {
                family: None,
                pattern: None,
                from_mod: Some(mod_id),
            },
        )
        .map(|assets| {
            assets
                .into_iter()
                .take(MOD_COMPOSE_TARGETS_LIMIT)
                .map(|asset| asset.target)
                .collect()
        })
        .unwrap_or_default();
        let display_name_edit = self
            .mod_meta
            .get(mod_id)
            .and_then(|meta| meta.display_name.clone())
            .unwrap_or_default();
        let summary_edit = self
            .mod_meta
            .get(mod_id)
            .and_then(|meta| meta.summary.clone())
            .unwrap_or_default();
        let description_edit = self
            .mod_meta
            .get(mod_id)
            .and_then(|meta| meta.description.clone())
            .unwrap_or_default();
        self.mod_info = Some(ModDetailsView {
            id: mod_id.to_string(),
            tab: ModDetailsTab::Overview,
            edits: ModDetailsEdits {
                display_name: display_name_edit,
                summary: summary_edit,
                description: description_edit,
                note: note_edit,
            },
            versions: None,
            files,
            readmes,
            source_root,
            new_category: String::new(),
            manual_step_peers,
            compose_targets,
            conflict_preview: None,
            step_targets: None,
        });
    }
}

