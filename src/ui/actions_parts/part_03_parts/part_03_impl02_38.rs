
impl SanAndreasModUi
{

    pub(super) fn prune_modloader_profiles(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root).and_then(|run_lock| {
            let prune = prune_stale_managed_profiles(&game_root)?;
            let Some(content) = prune.rendered else {
                return Ok(None);
            };
            let ini = game_root.join("modloader").join("modloader.ini");
            let journal = rewrite_game_file_journaled(
                &run_lock,
                GameFileRewrite {
                    game_root: &game_root,
                    path: &ini,
                    content: &content,
                    description: "modloader-prune",
                },
            )?;
            Ok(Some(journal))
        });
        match result
        {
            Ok(Some(journal)) => {
                self.last_error = None;
                self.status = format!("pruned ModLoader profiles; restore with {}", journal.display());
            }
            Ok(None) => {
                self.status = "no stale ModLoader profiles".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

