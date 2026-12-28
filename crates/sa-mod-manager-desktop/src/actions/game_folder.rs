//! Choosing, initializing and registering the game install folder.

use super::super::window::ManagerWindow;
use super::{load_instances, mark_instance_used, init_state, register_installs, unregister_instance};

impl ManagerWindow
{
    pub(crate) fn browse_game_folder(&mut self)
    {
        let mut dialog = rfd::FileDialog::new().set_title("Select a game install folder");
        let current = self.game_root();
        if current.is_dir()
        {
            dialog = dialog.set_directory(&current);
        }
        if let Some(path) = dialog.pick_folder()
        {
            self.open_folder(path.display().to_string());
        }
    }

}

impl ManagerWindow
{
    /// Open the folder that was typed as another game's. Returns whether it is open;
    /// the reason why it is not stays beside the field.
    pub(crate) fn open_typed_folder(&mut self) -> bool
    {
        let typed = self.inputs.typed_folder.text.clone().unwrap_or_default();
        // The Explorer copies a path in quotes.
        let folder = typed.trim().trim_matches('"').trim().to_string();
        let path = std::path::Path::new(&folder);
        if !path.is_absolute() || !path.is_dir()
        {
            let refused = if folder.is_empty() { "Type the whole path of a game's folder.".to_string() } else { format!("There is no folder {folder}.") };
            self.inputs.typed_folder.refused = Some(refused);
            return false;
        }
        self.inputs.typed_folder = Default::default();
        self.open_folder(folder);
        return true;
    }

    /// Open a folder. One that is already registered becomes the registry's last-used
    /// install, so CLI runs resolve the same root.
    fn open_folder(&mut self, folder: String)
    {
        if let Some(instance) = load_instances().into_iter().find(|instance| return instance.root.eq_ignore_ascii_case(&folder))
        {
            mark_instance_used(&instance.id);
        }
        // A variant belongs to the game it was chosen for.
        self.inputs.variant.clear();
        self.inputs.game_root = folder;
        self.refresh();
    }
}

impl ManagerWindow
{
    pub(crate) fn initialize_state(&mut self)
    {
        self.run_action("initialized manager state", |game_root| {
            init_state(game_root)
        });
    }
}

impl ManagerWindow
{

    /// Record the selected folder in the instance registry so it can be switched
    /// to by id later (`games --register` from the UI).
    pub(crate) fn register_current_install(&mut self)
    {
        let context = crate::game::GameContext::resolve(&self.game_root());
        if let Some(err) = context.ambiguity_error()
        {
            self.record_error(err);
            return;
        }
        let Some(install) = context.install.as_ref() else
        {
            self.status = "no supported game install at the selected folder".to_string();
            return;
        };
        match register_installs(std::slice::from_ref(install))
        {
            Ok(Some(path)) => {
                self.last_error = None;
                self.status = format!(
                    "registered {} in {}",
                    install.display_name,
                    path.display()
                );
            }
            Ok(None) => {
                self.status =
                    "install registry unavailable (no manager config directory)".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Drop one entry from the instance registry (the game files stay put).
    pub(crate) fn forget_instance(&mut self, id: &str)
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
