
impl SanAndreasModUi
{

    /// Add a separator at the given display slot (0 = top of the list).
    pub(super) fn add_separator(&mut self, position: usize)
    {
        let id = format!("sep-{}-{}", std::process::id(), unix_now());
        self.separators.push(Separator {
            id: id.clone(),
            name: "New separator".to_string(),
            position,
        });
        self.separators.sort_by_key(|separator| separator.position);
        self.persist_separators();
        // Drop straight into rename so the placeholder name can be replaced.
        self.separator_edit = Some((id, "New separator".to_string()));
    }
}

