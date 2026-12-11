
impl SanAndreasModUi
{

    /// Scan one mod's readme/notes and store any Nexus/GitHub candidate
    /// unconfirmed. The user confirms it before a check queries it.
    pub(super) fn detect_update_source_now(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        match detect_update_sources(&game_root, Some(mod_id), DryRun::Apply)
        {
            Ok(report) if report.candidates.is_empty() =>
            {
                self.status = report
                    .skipped
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("no update source found for {mod_id}"));
            }
            Ok(report)=> self.show_detected_update_source(mod_id, &report),
            Err(err) => self.record_error(err),
        }
    }
}

