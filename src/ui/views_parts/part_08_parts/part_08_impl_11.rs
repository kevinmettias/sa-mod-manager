
impl SanAndreasModUi
{

    /// A modinfo screenshot shipped with the package (Fluffy parity). The
    /// viewer is the system image viewer: the manager opens the file instead of
    /// taking on an image-decoding dependency for one preview.
    fn mod_details_screenshots(ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let Some(source_root) = &item.config.source_root else {
            return;
        };
        for metadata in &item.config.package_metadata
        {
            let Some(screenshot) = metadata.screenshot.as_deref() else {
                continue;
            };
            let parent = metadata
                .source
                .rsplit_once('/')
                .map(|(parent, _)| parent)
                .unwrap_or("");
            let path = source_root.join(parent).join(screenshot);
            if !path.is_file()
            {
                continue;
            }
            if ui
                .button("Open screenshot")
                .on_hover_text(path.display().to_string())
                .clicked()
                && let Err(err) = std::process::Command::new("explorer").arg(&path).spawn()
            {
                log_warn!("could not open screenshot {}: {err}", path.display());
            }
        }
    }
}

