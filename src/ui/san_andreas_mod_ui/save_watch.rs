//! Polls the live save root and save-set object store while the window is open,
//! refreshing the Completion and Map panels after a save write settles.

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
        let install_root = self.game_root();
        self.completion.refresh_after_save_change(&install_root);
        self.map_panel.refresh_after_save_change(&install_root);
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
        if let Some(root) = policy.save_root
        {
            roots.push(root);
        }
        roots.push(crate::workspace::save_objects_root(&game_root));
        roots.sort();
        roots.dedup();
        return roots;
    }
}
