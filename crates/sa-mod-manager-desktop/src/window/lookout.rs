//! Looking again and again at what changes outside of the window: saves on the disk, or a
//! game among the running programs. It is done off the window's own thread, and the
//! window is woken only when there is news. It stands beside a game most of the time.

use std::convert::Infallible;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use eframe::egui;

/// Looks until it is dropped.
pub(crate) struct Lookout<T>
{
    news: Receiver<T>,
    /// Nothing is sent here. The other end sees when it is gone.
    _open: Sender<Infallible>,
}

impl<T: Send + 'static> Lookout<T>
{
    /// Have `look` called at once, and again after every `pause`. It returns what is new.
    pub(crate) fn start(context: &egui::Context, pause: Duration, mut look: impl FnMut() -> Option<T> + Send + 'static) -> Self
    {
        let (sender, news) = channel();
        let (open, closed) = channel();
        let context = context.clone();
        std::thread::spawn(move || {
            loop
            {
                if let Some(found) = look()
                {
                    if sender.send(found).is_err()
                    {
                        return;
                    }
                    context.request_repaint();
                }
                if closed.recv_timeout(pause) != Err(RecvTimeoutError::Timeout)
                {
                    return;
                }
            }
        });
        return Self { news, _open: open };
    }

    /// What was found since the last time, the oldest first.
    pub(crate) fn news(&self) -> impl Iterator<Item = T> + '_
    {
        return self.news.try_iter();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    fn wait_until(is_so: impl Fn() -> bool)
    {
        let started = Instant::now();
        while !is_so()
        {
            assert!(started.elapsed() < Duration::from_secs(20), "it never came to that");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn the_window_is_woken_for_news_only()
    {
        let context = egui::Context::default();
        let woken = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&woken);
        context.set_request_repaint_callback(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        let looks = Arc::new(AtomicUsize::new(0));
        let looked = Arc::clone(&looks);
        let lookout = Lookout::start(&context, Duration::from_millis(1), move || {
            let look = looked.fetch_add(1, Ordering::SeqCst);
            return (look == 3).then_some("a save");
        });
        wait_until(|| return looks.load(Ordering::SeqCst) > 12);
        assert_eq!(woken.load(Ordering::SeqCst), 1);
        assert_eq!(lookout.news().collect::<Vec<_>>(), ["a save"]);
        assert_eq!(lookout.news().count(), 0, "it is told once");
    }

    #[test]
    fn nobody_looks_any_more_once_it_is_dropped()
    {
        let held = Arc::new(());
        let by_the_look = Arc::clone(&held);
        let lookout = Lookout::start(&egui::Context::default(), Duration::from_secs(600), move || {
            let _ = &by_the_look;
            return None::<()>;
        });
        assert_eq!(Arc::strong_count(&held), 2);
        drop(lookout);
        wait_until(|| return Arc::strong_count(&held) == 1);
    }
}
