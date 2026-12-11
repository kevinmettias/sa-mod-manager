
impl SanAndreasModUi
{

    pub(super) fn poll_vfs_launch(&mut self)
    {
        let Some(receiver) = self.launch.vfs.take() else {
            return;
        };
        match receiver.try_recv()
        {
            Ok(Ok(report))=> self.show_vfs_launch(&report),
            Ok(Err(err)) => self.record_error(err),
            Err(std::sync::mpsc::TryRecvError::Empty) =>
            {
                self.launch.vfs = Some(receiver);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) =>
            {
                self.record_error(AppError::Tool(
                    "the VFS launch ended unexpectedly".to_string(),
                ));
            }
        }
    }
}

