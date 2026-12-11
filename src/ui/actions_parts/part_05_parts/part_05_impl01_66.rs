
impl SanAndreasModUi
{

    pub(super) fn inspect_img_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect GTA SA IMG archive")
            .add_filter("IMG archive", &["img"])
            .pick_file()
        else {
            return;
        };
        match inspect_img_archive(&path, SAMPLE_BROWSE_LIMIT, None)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "IMG {}: {} entries, {} of entry data, {} out-of-bounds",
                    path.file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string()),
                    info.entries,
                    human_bytes(info.total_entry_bytes),
                    info.out_of_bounds
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

