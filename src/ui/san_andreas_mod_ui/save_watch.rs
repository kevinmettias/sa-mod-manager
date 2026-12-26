//! Polls the live save root and save-set object store while the window is open,
//! refreshing the Saves, Completion and Map panels after a save write settles.

use super::{Duration, Instant, PathBuf, SanAndreasModUi};
use crate::capabilities::world_map::watcher::SaveWatcher;

pub(in crate::ui) struct SaveWatchState
{
    roots: Vec<PathBuf>,
    watcher: SaveWatcher,
    last_poll: Instant,
}

impl SaveWatchState
{
    fn new(roots: Vec<PathBuf>) -> Result<Self, crate::prelude::AppError>
    {
        let watcher = SaveWatcher::new(roots.clone())?;
        return Ok(Self {
            roots,
            watcher,
            last_poll: Instant::now(),
        });
    }
}

impl SanAndreasModUi
{
    pub(super) fn tick_save_watcher(&mut self)
    {
        if self
            .save_watch
            .as_ref()
            .is_some_and(|state| return state.last_poll.elapsed() < Duration::from_millis(250))
        {
            return;
        }
        let roots = self.save_watch_roots();
        if self.save_watch.as_ref().is_none_or(|state| return state.roots != roots)
        {
            self.save_watch = SaveWatchState::new(roots).ok();
            return;
        }
        let Some(state) = self.save_watch.as_mut() else
        {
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

    /// Show what the save folder holds now. The panels read the save again when
    /// they are next drawn.
    pub(in crate::ui) fn saves_changed_on_disk(&mut self)
    {
        self.save_source.read_again();
        if self.save_panel.policy.is_some()
        {
            self.refresh_save_files();
        }
    }

    /// Point the save panels at the open game folder and profile, dropping what
    /// they show for another one.
    pub(super) fn follow_open_game(&mut self)
    {
        let game_root = self.game_root();
        if !self.save_source.open_for(&game_root, &self.selected_profile)
        {
            return;
        }
        self.completion.open_game(&game_root);
        self.map_panel.close_game();
        self.save_panel.policy = None;
        self.save_panel.newest = None;
    }

    fn save_watch_roots(&self) -> Vec<PathBuf>
    {
        let game_root = self.game_root();
        let policy = crate::workspace::resolve_save_policy(
            &game_root,
            &self.selected_profile,
            &crate::workspace::SavePolicyOverrides::default(),
        );
        let mut roots = Vec::new();
        if let Some(root) = policy.save_root.as_ref()
        {
            roots.push(root.clone());
        }
        // The whole save-set folder: switching a set's revision writes only its
        // index, not a new object.
        let objects = crate::workspace::save_objects_root(&game_root);
        roots.push(objects.parent().map_or_else(|| return objects.clone(), std::path::Path::to_path_buf));
        roots.sort();
        roots.dedup();
        return roots;
    }
}
