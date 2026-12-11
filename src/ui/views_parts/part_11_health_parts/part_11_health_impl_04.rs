/// Whether the fetch button is being armed or confirmed.
#[derive(Clone, Copy)]
enum FetchConfirmation
{
    Arm,
    Download,
}

impl FetchConfirmation
{
    fn is_armed(self) -> bool
    {
        return matches!(self, FetchConfirmation::Arm);
    }
}


impl SanAndreasModUi
{

    /// The two-click fetch confirmation: the first click arms the second.
    fn confirm_dependency_fetch(
        &mut self,
        status: &DependencyStatus,
        confirmation: FetchConfirmation,
    )
    {
        if confirmation.is_armed()
        {
            self.pending_fetch = Some(status.id.clone());
            self.status = format!("click Confirm fetch to download {}", status.name);
            return;
        }
        self.pending_fetch = None;
        let game_root = self.game_root();
        match fetch_dependency(
            &game_root,
            &status.id,
            DependencyFetch {
                confirmed: true,
                allow_unverified: false,
                url_override: None,
                sha_override: None,
            },
        )
        {
            Ok(path) =>
            {
                self.last_error = None;
                self.status = format!("fetched {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}

