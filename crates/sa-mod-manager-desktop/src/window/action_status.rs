//! Reporting an action's result or error in the status bar and the error banner.

use super::{Path, AppError};
use super::ManagerWindow;

impl ManagerWindow
{

    // ambiguity-entry: UI action runner
    pub(crate) fn run_action(
        &mut self,
        success_message: &str,
        action: impl FnOnce(&Path) -> Result<(), AppError>,
    )
    {
        let game_root = self.game_root();
        let result = match crate::game::ensure_unambiguous_root(&game_root)
        {
            Ok(()) => action(&game_root),
            Err(err) => Err(err),
        };
        let status_result = result.map(|_| success_message.to_string());
        self.set_action_result(success_message, status_result);
    }
}

impl ManagerWindow
{

    pub(crate) fn set_action_result(
        &mut self,
        success_message: &str,
        result: Result<String, AppError>,
    )
    {
        match result
        {
            Ok(detail) => {
                self.last_error = None;
                self.status = if detail == success_message {
                    success_message.to_string()
                } else {
                    format!("{success_message}: {detail}")
                };
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Surface an error both transiently (status bar) and persistently (a
    /// dismissible banner), so it is not lost the moment the next status arrives.
    pub(crate) fn record_error(&mut self, err: AppError)
    {
        let text = err.to_string();
        self.status = text.clone();
        self.last_error = Some(text);
    }
}
