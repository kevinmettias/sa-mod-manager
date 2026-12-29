//! The open game as its package knows it. To find that out takes reading the packages and
//! looking into the folder of the game, which a busy disk can make last for a second. So the
//! pages get what was found last, and it is looked up again beside them.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};
use crate::game::GameContext;

/// What was found is looked up again after so long.
const KEPT: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(crate) struct ResolvedGame
{
    known: RefCell<Option<Arc<GameContext>>>,
    found_at: Cell<Option<Instant>>,
    coming: RefCell<Option<Receiver<GameContext>>>,
}

impl ResolvedGame
{
    /// The game in this folder. Only a folder that was not open before is waited for.
    pub(crate) fn of(&self, root: &Path) -> Arc<GameContext>
    {
        self.take_what_came();
        let known = self.known.borrow().as_ref().filter(|known| return known.root == root).cloned();
        let Some(known) = known else
        {
            // What still comes is about another folder.
            self.coming.borrow_mut().take();
            return self.keep(GameContext::resolve(root));
        };
        let is_old = self.found_at.get().is_none_or(|since| return since.elapsed() >= KEPT);
        if is_old && self.coming.borrow().is_none()
        {
            self.look_again(root.to_path_buf());
        }
        return known;
    }

    fn keep(&self, game: GameContext) -> Arc<GameContext>
    {
        let game = Arc::new(game);
        self.known.replace(Some(Arc::clone(&game)));
        self.found_at.set(Some(Instant::now()));
        return game;
    }

    fn look_again(&self, root: PathBuf)
    {
        let (tell, coming) = channel();
        let look = move || {
            // Nobody waits for it any more when the folder was changed.
            let _ = tell.send(GameContext::resolve(&root));
        };
        if std::thread::Builder::new().name("resolved game".to_string()).spawn(look).is_ok()
        {
            self.coming.replace(Some(coming));
        }
    }

    fn take_what_came(&self)
    {
        let came = self.coming.borrow().as_ref().map(Receiver::try_recv);
        match came
        {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(Err(TryRecvError::Disconnected)) =>
            {
                self.coming.borrow_mut().take();
                self.found_at.set(Some(Instant::now()));
            }
            Some(Ok(game)) =>
            {
                self.coming.borrow_mut().take();
                self.keep(game);
            }
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_page_gets_what_is_known_and_another_folder_is_looked_up_at_once()
    {
        let open = ResolvedGame::default();
        let one = open.of(Path::new("X:/no-such-game/one"));
        assert!(Arc::ptr_eq(&one, &open.of(Path::new("X:/no-such-game/one"))), "nothing is read again");
        let two = open.of(Path::new("X:/no-such-game/two"));
        assert_eq!(two.root, Path::new("X:/no-such-game/two"));
    }

    #[test]
    fn what_is_old_is_shown_until_the_new_one_came()
    {
        let open = ResolvedGame::default();
        let root = Path::new("X:/no-such-game/one");
        let old = open.of(root);
        open.found_at.set(None);
        assert!(Arc::ptr_eq(&old, &open.of(root)), "nobody waits for the new one");
        assert!(open.coming.borrow().is_some(), "but it is on its way");
        let until = Instant::now() + Duration::from_secs(20);
        while Arc::ptr_eq(&old, &open.of(root)) && Instant::now() < until
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!Arc::ptr_eq(&old, &open.of(root)), "then it takes its place");
    }

    #[test]
    fn what_comes_late_for_another_folder_is_not_shown()
    {
        let open = ResolvedGame::default();
        open.of(Path::new("X:/no-such-game/one"));
        open.found_at.set(None);
        open.of(Path::new("X:/no-such-game/one"));
        for _ in 0..40
        {
            assert_eq!(open.of(Path::new("X:/no-such-game/two")).root, Path::new("X:/no-such-game/two"));
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
