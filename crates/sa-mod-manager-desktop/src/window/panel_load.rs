//! Reading a panel's data off the window's own thread, so opening a save or
//! decoding a map image never freezes the window.

use eframe::egui;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// One panel's reader. It remembers which revision of the save source its last
/// read answered, so a panel reads again only when that revision is behind.
pub(crate) struct PanelLoad<T>
{
    answered: Option<u64>,
    receiver: Option<Receiver<Result<T, String>>>,
}

impl<T> Default for PanelLoad<T>
{
    fn default() -> Self
    {
        return Self {
            answered: None,
            receiver: None,
        };
    }
}

impl<T: Send + 'static> PanelLoad<T>
{
    /// Start `work` for `revision` unless that revision was already answered or
    /// a read is still running; the running one finishes first.
    pub(crate) fn start_if_behind(
        &mut self,
        context: &egui::Context,
        revision: u64,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    )
    {
        if !self.is_behind(revision)
        {
            return;
        }
        let (sender, receiver) = channel();
        let context = context.clone();
        std::thread::spawn(move || {
            let result = work();
            // The panel may have been closed meanwhile; then nobody wants the result.
            let _ = sender.send(result);
            context.request_repaint();
        });
        self.answered = Some(revision);
        self.receiver = Some(receiver);
    }

    /// Take a revision as read, for tests that bring what it would have found.
    #[cfg(test)]
    pub(super) fn answer(&mut self, revision: u64)
    {
        self.answered = Some(revision);
    }

    /// The result of a read that has just ended.
    pub(crate) fn take_finished(&mut self) -> Option<Result<T, String>>
    {
        let received = self.receiver.as_ref()?.try_recv();
        return match received
        {
            Ok(result) =>
            {
                self.receiver = None;
                Some(result)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) =>
            {
                self.receiver = None;
                Some(Err("The save reader stopped unexpectedly; the log has the details.".to_string()))
            }
        };
    }

    /// Whether a read for `revision` would start now.
    pub(crate) fn is_behind(&self, revision: u64) -> bool
    {
        return self.receiver.is_none() && self.answered != Some(revision);
    }

    pub(crate) fn is_running(&self) -> bool
    {
        return self.receiver.is_some();
    }

    /// Drop a read that still runs: what it finds belongs to a game or profile
    /// the panel no longer shows. The next read starts without waiting for it.
    pub(crate) fn abandon(&mut self)
    {
        self.receiver = None;
        self.answered = None;
    }

    /// Read again at the next chance, whatever revision was answered.
    pub(crate) fn forget(&mut self)
    {
        self.answered = None;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::time::{Duration, Instant};

    fn wait_for(load: &mut PanelLoad<u32>) -> Result<u32, String>
    {
        let started = Instant::now();
        loop
        {
            if let Some(result) = load.take_finished()
            {
                return result;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "the worker never answered");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_panel_reads_once_per_revision_and_again_after_forgetting()
    {
        let context = egui::Context::default();
        let mut load = PanelLoad::default();
        load.start_if_behind(&context, 1, || return Ok(10));
        assert!(load.is_running());
        load.start_if_behind(&context, 2, || return Ok(20));
        assert_eq!(wait_for(&mut load), Ok(10), "the running read finishes first");

        load.start_if_behind(&context, 1, || return Ok(11));
        assert!(!load.is_running(), "revision 1 was answered");
        load.start_if_behind(&context, 2, || return Ok(20));
        assert_eq!(wait_for(&mut load), Ok(20));

        load.forget();
        load.start_if_behind(&context, 2, || return Ok(21));
        assert_eq!(wait_for(&mut load), Ok(21));
    }

    #[test]
    fn an_abandoned_read_is_never_shown_and_does_not_hold_up_the_next_one()
    {
        let context = egui::Context::default();
        let mut load = PanelLoad::default();
        let (release, wait) = channel::<()>();
        load.start_if_behind(&context, 1, move || {
            let _ = wait.recv_timeout(Duration::from_secs(20));
            return Ok(1);
        });
        load.abandon();
        assert!(!load.is_running());
        load.start_if_behind(&context, 1, || return Ok(2));
        let _ = release.send(());
        assert_eq!(wait_for(&mut load), Ok(2));
        assert!(load.take_finished().is_none(), "the abandoned read has nowhere to go");
    }

    #[test]
    fn a_reader_that_dies_is_reported_instead_of_loading_for_ever()
    {
        let context = egui::Context::default();
        let mut load: PanelLoad<u32> = PanelLoad::default();
        let (sender, receiver) = channel();
        drop(sender);
        load.receiver = Some(receiver);
        assert!(wait_for(&mut load).is_err());
        assert!(!load.is_running());
        load.start_if_behind(&context, 5, || return Ok(1));
        assert_eq!(wait_for(&mut load), Ok(1));
    }
}
