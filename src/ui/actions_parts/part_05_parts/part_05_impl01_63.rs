
impl SanAndreasModUi
{

    pub(super) fn unlink_dev_package_now(&mut self, id: &str)
    {
        match unlink_dev_package(&self.game_root(), id, None)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "unlinked {} from {} profile(s){}",
                    report.id,
                    report.profiles.len(),
                    if report.package_removed
                    {
                        "; package and config moved to trash"
                    }
                    else
                    {
                        ""
                    }
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

