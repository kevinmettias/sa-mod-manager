
impl SanAndreasModUi
{

    pub(super) fn inspect_save_file_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect GTA SA save")
            .add_filter("GTA SA save", &["b"])
            .pick_file()
        else {
            return;
        };
        match inspect_save_file(&path)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "save {}: {}{}{} checksum {}",
                    info.slot
                        .map(|slot| format!("slot {slot}"))
                        .unwrap_or_else(|| "slot ?".to_string()),
                    info.save_name
                        .as_deref()
                        .filter(|name| !name.is_empty())
                        .map(|name| format!(", {name}"))
                        .unwrap_or_default(),
                    info.money
                        .map(|money| format!(", ${money}"))
                        .unwrap_or_default(),
                    info.mission_count
                        .map(|missions| format!(", {missions} mission(s)"))
                        .unwrap_or_default(),
                    if info.checksum_ok { "ok" } else { "mismatch" }
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

