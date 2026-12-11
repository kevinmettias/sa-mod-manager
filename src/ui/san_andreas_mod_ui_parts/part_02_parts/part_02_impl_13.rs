
impl SanAndreasModUi
{

    pub(super) fn task_label(&self) -> Option<&str>
    {
        return self.task.as_ref().map(|task| task.label.as_str());
    }
}

