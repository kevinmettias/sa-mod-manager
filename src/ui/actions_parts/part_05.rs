use crate::prelude::*;

impl SanAndreasModUi
{
    /// Recompute the doctor report on demand. The Health tab calls this when it is
    /// opened or when the user presses Refresh; other views never pay the cost.
    pub(super) fn refresh_doctor(&mut self)
    {
        match collect_doctor_report(&self.game_root())
        {
            Ok(report) => {
                self.doctor = Some(report);
                self.last_error = None;
            }
            Err(err) => {
                self.doctor = None;
                self.last_error = Some(err.to_string());
            }
        }
    }
}
