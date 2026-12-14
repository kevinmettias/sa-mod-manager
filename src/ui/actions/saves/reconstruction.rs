//! Recording the current saves and reconstructing a profile from a save.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{SaveReconstruction, human_bytes, record_current_saves, reconstruct_save};

pub(in crate::ui::actions) const CANDIDATE_LIST_LIMIT: usize = 12;

impl SanAndreasModUi
{

    /// Summarize the save-to-profile reconstruction candidates.
    pub(in crate::ui::actions) fn show_reconstruction(&mut self, reconstruction: &SaveReconstruction)
    {
        let mut text = format!(
            "{} — {} candidate archive(s), timestamp inference",
            reconstruction.save,
            reconstruction.candidates.len()
        );
        if let Some(record) = &reconstruction.known_profile
        {
            text.push_str(&format!("\nrecorded profile: {}", record.profile));
        }
        for candidate in reconstruction.candidates.iter().take(CANDIDATE_LIST_LIMIT)
        {
            text.push_str(&format!(
                "\n[{}] {} ({} before)",
                candidate.confidence,
                candidate.archive,
                human_bytes(candidate.delta_seconds)
            ));
        }
        self.last_error = None;
        self.summaries.reconstruction = Some(text);

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn record_saves_now(&mut self)
    {
        let Some(policy) = self.save_panel.policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match record_current_saves(&game_root, &profile, &policy)
        {
            Ok(recorded) => {
                self.last_error = None;
                self.status = format!("recorded {recorded} save(s) for {profile}");
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn reconstruct_from_save_input(&mut self)
    {
        let typed = self.inputs.save.query.trim().to_string();
        let query = if typed.is_empty() {
            self.save_panel.files
                .first()
                .map(|save| save.path.clone())
                .unwrap_or_default()
        } else {
            typed
        };
        if query.is_empty()
        {
            self.status = "enter a save path or name to reconstruct".to_string();
            return;
        }
        let roots = crate::settings::default_mod_roots();
        if roots.is_empty()
        {
            self.status = "no mod roots configured; set mod_roots in the config".to_string();
            return;
        }
        let game_root = self.game_root();
        match reconstruct_save(&game_root, &query, &roots)
        {
            Ok(reconstruction)=> self.show_reconstruction(&reconstruction),
            Err(err) => {
                self.summaries.reconstruction = None;
                self.record_error(err);
            }
        }
    }
}
