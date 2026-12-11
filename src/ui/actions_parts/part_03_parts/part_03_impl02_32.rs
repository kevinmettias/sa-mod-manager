
impl SanAndreasModUi
{

    /// Summarize the save-to-profile reconstruction candidates.
    fn show_reconstruction(&mut self, reconstruction: &SaveReconstruction)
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

