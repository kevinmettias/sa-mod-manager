
impl SanAndreasModUi
{

    pub(super) fn save_nexus_key_from_ui(&mut self)
    {
        let key = self.nexus_key_input.trim().to_string();
        if key.is_empty()
        {
            self.status = "enter a Nexus API key first".to_string();
            return;
        }
        match set_nexus_api_key(&key)
        {
            Ok(()) =>
            {
                self.nexus_key_input.clear();
                self.last_error = None;
                self.status =
                    "Nexus API key saved to Windows Credential Manager".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

