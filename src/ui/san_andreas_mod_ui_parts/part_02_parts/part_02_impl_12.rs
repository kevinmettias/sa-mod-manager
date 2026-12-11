
impl SanAndreasModUi
{

    pub(super) fn is_busy(&self) -> bool
    {
        return self.task.is_some();
    }
}

