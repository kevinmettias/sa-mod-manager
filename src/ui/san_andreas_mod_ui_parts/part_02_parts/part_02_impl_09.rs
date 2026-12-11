
impl SanAndreasModUi
{

    /// Start a long-running operation off the UI thread. Only one runs at a time;
    /// the worker wakes the UI via `request_repaint` when it finishes.
    pub(super) fn spawn_task(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        // rust-closure: allow: the worker closure crosses the thread::spawn boundary
        // rust-lifetime: allow: thread::spawn owns the closure after this stack frame returns
        work: impl FnOnce() -> TaskResult + Send + 'static,
    )
    {
        if self.task.is_some()
        {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = work();
            if sender.send(result).is_err()
            {
                log_warn!("background task finished after its receiver was dropped");
            }
            ctx.request_repaint();
        });
        self.last_error = None;
        self.status = format!("working: {label}…");
        self.task = Some(BackgroundTask {
            label: label.to_string(),
            receiver,
        });
    }
}

