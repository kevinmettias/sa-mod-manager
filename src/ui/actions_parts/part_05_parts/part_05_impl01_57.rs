
impl SanAndreasModUi
{

    pub(super) fn clear_nexus_key_from_ui(&mut self)
    {
        match clear_nexus_api_key()
        {
            Ok(()) =>
            {
                self.last_error = None;
                self.status =
                    "Nexus API key cleared from Windows Credential Manager".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

