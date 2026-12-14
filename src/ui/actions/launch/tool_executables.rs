//! Adding, removing and browsing for the external tools the Play target list launches.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{AppError, Executable, state_directory, write_executables};

impl SanAndreasModUi
{
    pub(in crate::ui) fn add_executable(&mut self)
    {
        let name = self.new_tool_name.trim().to_string();
        let path = self.new_tool_path.trim().to_string();
        if name.is_empty() || path.is_empty()
        {
            self.record_error(AppError::Usage(
                "a run target needs both a name and an executable path".to_string(),
            ));
            return;
        }
        let mut executables = self.executables.to_vec();
        executables.push(Executable {
            name,
            path,
            args: self.new_tool_args.trim().to_string(),
        });
        let state_root = state_directory(&self.game_root());
        match write_executables(&state_root, &executables)
        {
            Ok(()) => self.after_added_executable(),
            Err(err) => self.record_error(err),
        }
    }

    pub(in crate::ui::actions) fn after_added_executable(&mut self)
    {
        self.new_tool_name.clear();
        self.new_tool_path.clear();
        self.new_tool_args.clear();
        self.status = "added run target".to_string();
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }

    pub(in crate::ui) fn remove_executable(&mut self, index: usize)
    {
        if index >= self.executables.len()
        {
            return;
        }
        let mut executables = self.executables.to_vec();
        executables.remove(index);
        let state_root = state_directory(&self.game_root());
        match write_executables(&state_root, &executables)
        {
            Ok(()) => self.after_removed_executable(),
            Err(err) => self.record_error(err),
        }
    }

    pub(in crate::ui::actions) fn after_removed_executable(&mut self)
    {
        self.selected_run_target = 0;
        self.status = "removed run target".to_string();
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }
    pub(in crate::ui) fn browse_tool_path(&mut self)
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Select a tool executable")
            .add_filter("Executables", &["exe", "bat", "cmd"])
            .pick_file()
        {
            if self.new_tool_name.trim().is_empty()
            {
                if let Some(stem) = path.file_stem()
                {
                    self.new_tool_name = stem.to_string_lossy().to_string();
                }
            }
            self.new_tool_path = path.display().to_string();
        }
    }

}
