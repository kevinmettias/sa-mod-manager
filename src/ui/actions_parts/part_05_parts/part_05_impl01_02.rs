
impl SanAndreasModUi
{

    /// Show a recovered interrupted install and refresh the library and doctor views.
    fn show_install_recovered(&mut self, txid: &str)
    {
        self.last_error = None;
        self.status = format!("recovered interrupted install {txid}");
        self.refresh();
        self.refresh_doctor();
    
    }
}

