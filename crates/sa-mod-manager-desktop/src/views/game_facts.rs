//! What the bars of the window say about the open game. It is read from the
//! packages and the list of registered games, so it is kept for a moment
//! and then read again beside the page, which never waits for it.

use eframe::egui;
use std::path::Path;
use std::sync::Arc;
use crate::planning::ContentCategories;
use super::{ContentCategory, RuntimeCapability, load_instances};

/// After this many seconds the facts are read again.
const KEPT_SECONDS: f64 = 2.0;

#[derive(Debug)]
pub(super) struct GameFacts
{
    root: String,
    read_at: f64,
    /// The install's own name, or that of its folder.
    pub(super) name: String,
    /// The name and the id of each variant the install has.
    pub(super) variants: Vec<(String, String)>,
    /// The name of the loader with folder priorities, when the package has one.
    pub(super) loader: Option<String>,
    /// How this game is kept on the screen beside another window.
    pub(super) run_in_window: Option<String>,
    /// The kinds of files that mods of this game bring.
    pub(super) kinds: Vec<ContentCategory>,
}

impl GameFacts
{
    pub(super) fn of(context: &egui::Context, game_root: &str) -> Arc<Self>
    {
        let root = game_root.trim();
        let id = egui::Id::new("game_facts");
        let now = context.input(|input| return input.time);
        let kept = context.data(|data| return data.get_temp::<Arc<Self>>(id));
        if let Some(facts) = kept.filter(|facts| return facts.root == root)
        {
            let asked = id.with("asked");
            let last = context.data(|data| return data.get_temp::<f64>(asked)).unwrap_or(facts.read_at).max(facts.read_at);
            if now - last >= KEPT_SECONDS
            {
                context.data_mut(|data| data.insert_temp(asked, now));
                Self::read_beside(context.clone(), (id, root.to_string()), now);
            }
            return facts;
        }
        let facts = Arc::new(Self::read(root, now));
        context.data_mut(|data| data.insert_temp(id, facts.clone()));
        return facts;
    }

    /// Read them again without anybody waiting, and keep them unless another folder was
    /// opened meanwhile.
    fn read_beside(context: egui::Context, (id, root): (egui::Id, String), now: f64)
    {
        let read = move || {
            let facts = Arc::new(Self::read(&root, now));
            context.data_mut(|data| {
                if data.get_temp::<Arc<Self>>(id).is_some_and(|shown| return shown.root == facts.root)
                {
                    data.insert_temp(id, facts);
                }
            });
        };
        // Without a thread the old ones stay, until the next time.
        let _ = std::thread::Builder::new().name("game facts".to_string()).spawn(read);
    }

    fn read(root: &str, now: f64) -> Self
    {
        let game = crate::game::GameContext::resolve(Path::new(root));
        let runtime = game.infrastructure_spec().and_then(|spec| return spec.runtime_with(RuntimeCapability::FolderPriorities));
        let loader = runtime.map(|runtime| return runtime.name.clone());
        let registered = load_instances().into_iter().find(|install| return install.root == root).map(|install| return install.display_name);
        let found = game.install.as_ref();
        let name = registered.or_else(|| return found.map(|install| return install.display_name.clone()));
        let variants = found.map(|install| {
            return install.variants.iter().map(|variant| return (variant.display_name.clone(), variant.id.clone())).collect();
        });
        return Self {
            root: root.to_string(),
            read_at: now,
            name: name.unwrap_or_else(|| return folder_name(root)),
            variants: variants.unwrap_or_default(),
            loader,
            run_in_window: game.metadata().and_then(|metadata| return metadata.run_in_window.clone()),
            kinds: ContentCategories::of_game(Path::new(root)).all().collect(),
        };
    }
}

fn folder_name(root: &str) -> String
{
    let name = Path::new(root).file_name().map(|name| return name.to_string_lossy().into_owned());
    return name.unwrap_or_else(|| return "Choose a game".to_string());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_folder_that_is_no_game_is_called_by_its_name()
    {
        assert_eq!(folder_name("X:/games/Somewhere"), "Somewhere");
        assert_eq!(folder_name(""), "Choose a game");
    }

    #[test]
    fn the_facts_are_kept_until_another_folder_is_opened()
    {
        let context = egui::Context::default();
        let first = GameFacts::of(&context, "X:/no-such-game/one");
        assert!(Arc::ptr_eq(&first, &GameFacts::of(&context, " X:/no-such-game/one ")));
        assert_eq!(GameFacts::of(&context, "X:/no-such-game/two").name, "two");
    }
}
