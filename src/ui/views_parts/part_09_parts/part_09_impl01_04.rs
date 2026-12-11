
impl SanAndreasModUi
{

    fn environment_built_panel(&self, ui: &mut egui::Ui, status: &CowStatus)
    {

            ui.label(format!("Built at {}", status.environment_root));
            if let Some(manifest) = &status.manifest
            {
                ui.weak(format!(
                    "{} base files ({} linked, {} copied), {} overlay files, {}",
                    manifest.stats.base.files,
                    manifest.stats.base.linked,
                    manifest.stats.base.copied,
                    manifest.stats.overlay_files,
                    human_bytes(manifest.stats.copied_bytes)
                ));
                if !manifest.recipe_sha256.is_empty()
                {
                    ui.weak(format!("recipe: {}", manifest.recipe_sha256));
                }
                if let Some(version) = manifest.game_version.as_deref()
                {
                    ui.weak(format!("game version: {version}"));
                }
            }
            ui.weak(if status.write_isolated
            {
                "Write isolation: no base file is hardlinked; each is copied or \
                 block-cloned, so an in-place write cannot reach the install."
            }
            else
            {
                "Write isolation: partial â€” this environment was built with --hardlink \
                 (shared storage); an in-place write can reach the base install. Rebuild \
                 without --hardlink for a full barrier."
            });
            if status.stale
            {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    if status.game_version_changed
                    {
                        "The installed game version changed since this environment was \
                         built; rebuild before launching."
                    }
                    else
                    {
                        "The profile changed since this environment was built; rebuild \
                         before launching."
                    },
                );
            }
            ui.weak(
                "Launch verifies every file first; a tampered tree is refused so the \
                 base install cannot be written accidentally.",
            );
    }
}

