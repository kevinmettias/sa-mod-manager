
impl SanAndreasModUi
{

    /// Show what a portable profile import brought in and what needs attention.
    fn show_bundle_import(&mut self, import: ProfileBundleImport)
    {
        self.last_error = None;
        let missing = if import.missing_library.is_empty()
        {
            String::new()
        }
        else
        {
            format!(
                "; {} mod source(s) missing, re-import those packages",
                import.missing_library.len()
            )
        };
        let mismatched = if import.content_mismatches.is_empty()
        {
            String::new()
        }
        else
        {
            format!(
                "; {} source(s) differ from the bundle's recorded identity",
                import.content_mismatches.len()
            )
        };
        let launcher = import
            .dropped_launcher
            .as_ref()
            .map(|launcher| format!("; its launcher outside the game folder ({launcher}) was not imported"))
            .unwrap_or_default();
        let save_folders = if import.dropped_save_folders.is_empty()
        {
            String::new()
        }
        else
        {
            "; its save folder settings name the exporter's folders and were not imported".to_string()
        };
        self.status = format!(
            "imported profile {} ({} mod config(s), {} kept){}{}{}{}",
            import.profile,
            import.imported_mods,
            import.kept_existing,
            missing,
            mismatched,
            launcher,
            save_folders
        );
        self.selected_profile = import.profile;
        self.refresh();

    }
}

