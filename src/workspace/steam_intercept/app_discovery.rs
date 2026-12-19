//! Finding the supported Steam installs the launch prompt wraps.

use std::path::Path;
use super::{PathBuf, SteamInterceptApp};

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
        let context = crate::game::GameContext::resolve(root);
        if let Some(install) = context.install.as_ref()
        {
            let install_root = PathBuf::from(&install.root);
            let Some(app_id) = steam_app_id_for_root(&install_root) else
            {
                continue;
            };
            push_intercept_app(
                &mut apps,
                SteamInterceptApp {
                    app_id,
                    game_root: install.root.clone(),
                    display_name: install.display_name.clone(),
                },
            );
        }
        else if let Some(external) = context.external_install()
        {
            let app_id = context
                .save_spec()
                .and_then(|spec| spec.steam_app_id.clone())
                .or_else(|| steam_app_id_for_root(Path::new(&external.root)));
            let Some(app_id) = app_id else
            {
                continue;
            };
            push_intercept_app(
                &mut apps,
                SteamInterceptApp {
                    app_id,
                    game_root: external.root.display().to_string(),
                    display_name: external.display_name,
                },
            );
        }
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
