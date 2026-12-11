
impl SanAndreasModUi
{

    pub(super) fn poll_managed_launch(&mut self)
    {
        let Some(receiver) = self.launch.managed.take() else {
            return;
        };
        match receiver.try_recv()
        {
            Ok(Ok(report))=> self.show_managed_launch(&report),
            Ok(Err(err)) => self.record_error(err),
            Err(std::sync::mpsc::TryRecvError::Empty) =>
            {
                self.launch.managed = Some(receiver);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) =>
            {
                self.record_error(AppError::Tool(
                    "the managed environment launch ended unexpectedly".to_string(),
                ));
            }
        }
    }
}

