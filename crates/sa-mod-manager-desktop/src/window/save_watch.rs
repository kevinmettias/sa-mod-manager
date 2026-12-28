//! Polls what decides which save the panels show while the window is open: the
//! live save root, the save-set object store, a save picked by hand, and the
//! profile settings that choose between them. The Saves, Completion and Map
//! panels are refreshed once a write settles.

use eframe::egui;
use super::{Duration, PathBuf, ManagerWindow};
use super::lookout::Lookout;
use super::save_source::SavePlace;
use crate::capabilities::world_map::watcher::SaveWatcher;

/// The pause between two looks. A write takes a second to settle in any case.
const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// What the window reads saves for. Whoever changes it has the panels read
/// again, so the watcher only follows.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shown
{
    game_root: PathBuf,
    profile: String,
    picked: Option<SavePlace>,
}

/// Where the saves of what the window shows come from. All of it is read from
/// disk, so it changes under the window: on the Saves tab, by a command, or
/// when a game makes its save folder.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SaveOrigins
{
    roots: Vec<PathBuf>,
    save_set: Option<String>,
    active_profile: String,
}

pub(crate) struct SaveWatchState
{
    shown: Shown,
    lookout: Lookout<SaveNews>,
}

/// The saves of what is shown are others now.
struct SaveNews
{
    /// They come from other folders as well.
    has_other_roots: bool,
}

/// What was seen at the last look.
struct SaveLook
{
    shown: Shown,
    origins: SaveOrigins,
    /// None when a folder could not be listed.
    watcher: Option<SaveWatcher>,
}

impl SaveLook
{
    /// The files there now count as seen.
    fn new(shown: Shown) -> Self
    {
        let origins = save_origins(&shown);
        let watcher = SaveWatcher::new(origins.roots.clone()).ok();
        return Self { shown, origins, watcher };
    }

    fn look(&mut self) -> Option<SaveNews>
    {
        let origins = save_origins(&self.shown);
        if let Some(watcher) = self.watcher.as_mut().filter(|_| return origins == self.origins)
        {
            let change = watcher.poll().ok().flatten();
            return change.map(|_| return SaveNews { has_other_roots: false });
        }
        // A folder that cannot be listed now is tried again at the next look.
        let watcher = SaveWatcher::new(origins.roots.clone()).ok()?;
        let has_other_roots = origins.roots != self.origins.roots;
        (self.origins, self.watcher) = (origins, Some(watcher));
        return Some(SaveNews { has_other_roots });
    }
}

impl ManagerWindow
{
    pub(crate) fn tick_save_watcher(&mut self, context: &egui::Context)
    {
        let shown = Shown {
            game_root: self.game_root(),
            profile: self.selected_profile.clone(),
            picked: self.save_source.picked().cloned(),
        };
        let Some(state) = self.save_watch.as_ref().filter(|state| return state.shown == shown) else
        {
            // Looked at here for the first time, so that nothing written from now on is missed.
            let mut look = SaveLook::new(shown.clone());
            let lookout = Lookout::start(context, POLL_INTERVAL, move || return look.look());
            self.save_watch = Some(SaveWatchState { shown, lookout });
            return;
        };
        let news: Vec<SaveNews> = state.lookout.news().collect();
        if news.is_empty()
        {
            return;
        }
        if news.iter().any(|news| return news.has_other_roots)
        {
            // The list of saves still names the old folder; the tab that shows
            // it looks the folder up again.
            self.save_panel.policy = None;
        }
        self.saves_changed_on_disk();
    }

    /// Show what the save folder holds now. The panels read the save again when
    /// they are next drawn.
    pub(crate) fn saves_changed_on_disk(&mut self)
    {
        self.save_source.read_again();
        self.map_panel.pins.read_again();
        self.editor_follows_its_save();
        self.review_follows_its_save();
        if self.save_panel.policy.is_some()
        {
            self.refresh_save_files();
        }
    }
}

fn save_origins(shown: &Shown) -> SaveOrigins
{
    let game_root = &shown.game_root;
    let policy = crate::workspace::resolve_save_policy(
        game_root,
        &shown.profile,
        &crate::workspace::SavePolicyOverrides::default(),
    );
    let mut roots = Vec::new();
    if let Some(root) = policy.save_root.as_ref()
    {
        roots.push(root.clone());
    }
    // The whole save-set folder: switching a set's revision writes only its
    // index, not a new object.
    let objects = crate::workspace::save_objects_root(game_root);
    roots.push(objects.parent().map_or_else(|| return objects.clone(), std::path::Path::to_path_buf));
    // A save picked elsewhere is watched alone: its folder can be anything.
    if let Some(SavePlace::File(path)) = &shown.picked
    {
        roots.push(path.clone());
    }
    roots.sort();
    roots.dedup();
    let save_set = crate::workspace::load_profile_for_edit(game_root, &shown.profile)
        .ok()
        .and_then(|profile| return crate::workspace::profile_save_set(&profile));
    return SaveOrigins {
        roots,
        save_set,
        active_profile: crate::workspace::read_active_profile(game_root),
    };
}

#[cfg(test)]
mod tests;
