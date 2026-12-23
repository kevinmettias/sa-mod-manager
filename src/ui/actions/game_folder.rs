//! Choosing, initializing and registering the game install folder.

use super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{load_instances, mark_instance_used, init_state, discover_install_at, register_external_installs, register_installs, unregister_instance};

impl SanAndreasModUi
{
    pub(in crate::ui) fn browse_game_folder(&mut self)
    {
        let mut dialog = rfd::FileDialog::new().set_title("Select a game install folder");
        let current = self.game_root();
        if current.is_dir()
        {
            dialog = dialog.set_directory(&current);
        }
        if let Some(path) = dialog.pick_folder()
        {
            self.inputs.game_root = path.display().to_string();
            // A folder that is already registered becomes the registry's
            // last-used install, so CLI runs resolve the same root.
            let selected = self.inputs.game_root.clone();
            if let Some(instance) = load_instances()
                .into_iter()
                .find(|instance| instance.root.eq_ignore_ascii_case(&selected))
            {
                mark_instance_used(&instance.id);
            }
            self.refresh();
        }
    }

}

impl SanAndreasModUi
{
    pub(in crate::ui) fn initialize_state(&mut self)
    {
        self.run_action("initialized manager state", |game_root| {
            init_state(game_root)
        });
    }
}

impl SanAndreasModUi
{

    /// Record the selected folder in the instance registry so it can be switched
    /// to by id later (`games --register` from the UI).
    pub(in crate::ui) fn register_current_install(&mut self)
    {
        let context = crate::game::GameContext::resolve(&self.game_root());
        if let Some(err) = context.ambiguity_error()
        {
            self.record_error(err);
            return;
        }
        let registered = if let Some(install) = context.install.as_ref()
        {
            register_installs(std::slice::from_ref(install))
                .map(|path| (install.display_name.clone(), path))
        }
        else if let Some(external) = context.external_install()
        {
            register_external_installs(std::slice::from_ref(&external))
                .map(|path| (external.display_name, path))
        }
        else
        {
            self.status = "no supported game install at the selected folder".to_string();
            return;
        };
        match registered
        {
            Ok((display_name, Some(path))) => {
                self.last_error = None;
                self.status = format!(
                    "registered {display_name} in {}",
                    path.display()
                );
            }
            Ok((_, None)) => {
                self.status =
                    "install registry unavailable (no manager config directory)".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    /// Drop one entry from the instance registry (the game files stay put).
    pub(in crate::ui) fn forget_instance(&mut self, id: &str)
    {
        match unregister_instance(id)
        {
            Ok(true) => {
                self.last_error = None;
                self.status = format!("forgot registered install {id}");
            }
            Ok(false) => {
                self.status = format!("install {id} was not registered");
            }
            Err(err) => self.record_error(err),
        }
    }
}
