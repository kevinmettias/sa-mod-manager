
impl SanAndreasModUi
{

    pub(super) fn poll_task(&mut self)
    {
        let Some(task) = self.task.as_ref() else {
            return;
        };
        match task.receiver.try_recv()
        {
            Ok(result) => {
                self.task = None;
                self.apply_task_result(result);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.task = None;
                self.record_error(AppError::Tool(
                    "background task ended unexpectedly".to_string(),
                ));
            }
        }
    }
}

