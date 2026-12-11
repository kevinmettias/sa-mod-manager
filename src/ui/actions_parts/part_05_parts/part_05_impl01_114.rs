
impl SanAndreasModUi
{

    /// Write the durable `report state` document through a save dialog, as
    /// Markdown or JSON by extension. Read-only: composes the profile, mods,
    /// preflight, conflicts, dependencies, baseline and trash picture.
    pub(super) fn export_state_report(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export state report")
            .set_file_name("state-report.md")
            .add_filter("Markdown", &["md"])
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return;
        };
        let game_root = self.game_root();
        let result = (|| -> Result<PathBuf, AppError> {
            let report = collect_state_report(&game_root)?;
            let as_json = path
                .extension()
                .and_then(OsStr::to_str)
                .map(|ext| ext.eq_ignore_ascii_case("json"))
                .unwrap_or(false);
            let text = if as_json
            {
                let mut text = serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize state report: {err}")))?;
                text.push('\n');
                text
            }
            else
            {
                render_state_report_markdown(&report)
            };
            if let Some(parent) = path.parent()
            {
                fs::create_dir_all(parent)?;
            }
            write_text_atomic(&path, &text)?;
            return Ok(path);
        })();
        match result
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!("exported state report: {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}

