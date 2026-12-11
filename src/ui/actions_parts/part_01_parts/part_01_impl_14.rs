
impl SanAndreasModUi
{

    /// Jump to the Content tab focused on one mod: scan if needed, then filter
    /// the viewer to that mod's files (optionally only its conflicts). Powers the
    /// per-mod "Show files / Show conflicts" cross-link from the load-order list.
    pub(super) fn focus_mod_in_content(&mut self, mod_id: &str, focus: ContentFocus)
    {
        if self.content.index.is_none()
        {
            self.rescan_content();
        }
        self.content.category = None;
        self.content.search = mod_id.to_string();
        self.content.conflicts_only = matches!(focus, ContentFocus::ConflictsOnly);
        self.tab = crate::ui::state::UiTab::Content;
    }
}

