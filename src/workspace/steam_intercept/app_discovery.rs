//! Finding the supported Steam installs the launch prompt wraps.

use std::path::Path;
use super::{PathBuf, SteamInterceptApp, discover_install_at};

/// The supported installs the wrapper should cover. With no explicit roots the
/// manager asks Steam's libraries and the game adapters, so a future supported
/// game needs no hardcoded app id here.
pub(crate) fn discover_steam_intercept_apps(game_roots: &[PathBuf]) -> Vec<SteamInterceptApp>
{
    let mut apps: Vec<SteamInterceptApp> = Vec::new();
    if game_roots.is_empty()
    {
        for library in super::super::steam::collect_steam_library_inventory(&[])
        {
            for install in library.installs
            {
                let root = PathBuf::from(&install.root);
                let Some(app_id) = steam_app_id_for_root(&root) else {
                    continue;
                };
                push_intercept_app(
                    &mut apps,
                    SteamInterceptApp {
                        app_id,
                        game_root: install.root,
                        display_name: install.display_name,
                    },
                );
            }
        }
        return apps;
    }
    for root in game_roots
    {
        let Some(install) = discover_install_at(root) else {
            continue;
        };
        let install_root = PathBuf::from(&install.root);
        let Some(app_id) = steam_app_id_for_root(&install_root) else {
            continue;
        };
        push_intercept_app(
            &mut apps,
            SteamInterceptApp {
                app_id,
                game_root: install.root,
                display_name: install.display_name,
            },
        );
    }
    return apps;
}

pub(super) fn steam_app_id_for_root(root: &Path) -> Option<String>
{
    return super::super::steam::collect_steam_status(&[(String::new(), root.to_path_buf())])
        .into_iter()
        .next()
        .and_then(|status| status.app_id);
}

pub(super) fn push_intercept_app(apps: &mut Vec<SteamInterceptApp>, app: SteamInterceptApp)
{
    if apps.iter().any(|known| known.app_id == app.app_id)
    {
        return;
    }
    apps.push(app);
}
