//! Polls what decides which save the panels show while the window is open: the
//! live save root, the save-set object store, a save picked by hand, and the
//! profile settings that choose between them. The Saves, Completion and Map
//! panels are refreshed once a write settles.

use super::{Duration, Instant, PathBuf, SanAndreasModUi};
use super::save_source::SavePlace;
use crate::capabilities::world_map::watcher::SaveWatcher;

const POLL_INTERVAL: Duration = Duration::from_millis(250);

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

pub(in crate::ui) struct SaveWatchState
{
    shown: Shown,
    origins: SaveOrigins,
    watcher: SaveWatcher,
    last_poll: Instant,
}

impl SaveWatchState
{
    fn new(shown: Shown, origins: SaveOrigins) -> Result<Self, crate::prelude::AppError>
    {
        let watcher = SaveWatcher::new(origins.roots.clone())?;
        return Ok(Self {
            shown,
            origins,
            watcher,
            last_poll: Instant::now(),
        });
    }
}

impl SanAndreasModUi
{
    pub(in crate::ui) fn tick_save_watcher(&mut self)
    {
        if self
            .save_watch
            .as_ref()
            .is_some_and(|state| return state.last_poll.elapsed() < POLL_INTERVAL)
        {
            return;
        }
        let shown = Shown {
            game_root: self.game_root(),
            profile: self.selected_profile.clone(),
            picked: self.save_source.picked().cloned(),
        };
        let origins = save_origins(&shown);
        let Some(state) = self.save_watch.as_mut().filter(|state| {
            return state.shown == shown && state.origins == origins;
        }) else
        {
            self.watch_saves_of(shown, origins);
            return;
        };
        state.last_poll = Instant::now();
        let changed = match state.watcher.poll()
        {
            Ok(change) => change.is_some(),
            Err(_) => false,
        };
        if !changed
        {
            return;
        }
        self.saves_changed_on_disk();
    }

    /// Start watching. The files there now count as seen, so when they come
    /// from another place than before, the panels have to read them.
    fn watch_saves_of(&mut self, shown: Shown, origins: SaveOrigins)
    {
        let before = self.save_watch.as_ref().filter(|state| return state.shown == shown);
        let is_moved = before.is_some();
        let has_other_roots = before.is_some_and(|state| return state.origins.roots != origins.roots);
        match SaveWatchState::new(shown, origins)
        {
            Ok(state) => self.save_watch = Some(state),
            Err(_) =>
            {
                // A folder that cannot be listed now is tried again at the next poll.
                if let Some(state) = self.save_watch.as_mut()
                {
                    state.last_poll = Instant::now();
                }
                return;
            }
        }
        if has_other_roots
        {
            // The list of saves still names the old folder; the tab that shows
            // it looks the folder up again.
            self.save_panel.policy = None;
        }
        if is_moved
        {
            self.saves_changed_on_disk();
        }
    }

    /// Show what the save folder holds now. The panels read the save again when
    /// they are next drawn.
    pub(in crate::ui) fn saves_changed_on_disk(&mut self)
    {
        self.save_source.read_again();
        self.map_panel.pins.read_again();
        if self.save_panel.policy.is_some()
        {
            self.refresh_save_files();
        }
    }

    /// Point the save panels at the open game folder and profile, dropping what
    /// they show for another one.
    pub(in crate::ui) fn follow_open_game(&mut self)
    {
        let game_root = self.game_root();
        let rested = self.map_panel.pins.write_rested();
        self.report_unkept(rested);
        if !self.save_source.open_for(&game_root, &self.selected_profile)
        {
            return;
        }
        let kept = self.map_panel.pins.flush();
        self.report_unkept(kept);
        let view = self.view_now();
        self.completion.open_game(&game_root);
        self.map_panel.close_game();
        self.show_view_of(&game_root, view);
        self.save_panel.policy = None;
        self.save_panel.newest = None;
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
