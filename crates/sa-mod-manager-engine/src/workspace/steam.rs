mod game_status;
mod app_manifest;
mod key_values;
mod install_location;
mod path_comparison;
mod library_inventory;
mod client_roots;
mod windows_registry;
mod workshop_inventory;

pub use self::game_status::{collect_steam_status, no_instances_error, render_steam_status};
pub(crate) use self::game_status::SteamGameStatus;
use self::app_manifest::find_app_manifest;
use self::key_values::{quoted_tokens, KEY_VALUE_TOKENS};
pub use self::install_location::steam_library_root_for_game;
use self::install_location::steam_library_for;
pub(crate) use self::path_comparison::comparable_path;
use self::path_comparison::{has_ignoring_case_prefix, is_same_path};
pub(crate) use self::library_inventory::collect_steam_library_roots;
pub use self::library_inventory::{collect_steam_library_inventory, render_steam_libraries, steam_game_folders};
pub(crate) use self::client_roots::steam_client_roots;
pub use self::workshop_inventory::{collect_workshop_inventory, render_workshop_inventory};

#[cfg(test)]
mod tests;
