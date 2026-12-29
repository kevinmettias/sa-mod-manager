//! Work that takes a while, on a thread of its own, for a page that asks at every frame whether it is done.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use eframe::egui;
use crate::live_memory::scan::Progress;
use crate::prelude::AppError;

/// Dropping it tells the work to stop.
pub(crate) struct Job<Answer>
{
    answer: Arc<Mutex<Option<Result<Answer, AppError>>>>,
    progress: Arc<Progress>,
}

impl<Answer: Send + 'static> Job<Answer>
{
    pub(super) fn begin(context: &egui::Context, work: impl FnOnce(&Progress) -> Result<Answer, AppError> + Send + 'static) -> Self
    {
        let answer = Arc::new(Mutex::new(None));
        let progress = Arc::new(Progress::default());
        let (into, seen, context) = (Arc::clone(&answer), Arc::clone(&progress), context.clone());
        std::thread::spawn(move || {
            let done = work(&seen);
            *into.lock().unwrap_or_else(PoisonError::into_inner) = Some(done);
            context.request_repaint();
        });
        return Self { answer, progress };
    }

    /// The answer, once. Afterwards there is none.
    pub(super) fn take(&self) -> Option<Result<Answer, AppError>>
    {
        return self.answer.lock().unwrap_or_else(PoisonError::into_inner).take();
    }

    pub(crate) fn stop(&self)
    {
        self.progress.is_cancelled.store(true, Ordering::Relaxed);
    }

    /// How far it is, from 0 to 1.
    pub(crate) fn part_done(&self) -> f32
    {
        let [done, total] = [&self.progress.done, &self.progress.total].map(|count| return count.load(Ordering::Relaxed));
        // cast: allow a bar shows a hundredth at the finest
        return if total == 0 { 0.0 } else { (done as f32 / total as f32).min(1.0) };
    }
}

impl<Answer> Drop for Job<Answer>
{
    fn drop(&mut self)
    {
        self.progress.is_cancelled.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests
{
    use std::time::{Duration, Instant};
    use super::*;

    #[test]
    fn a_job_is_told_to_stop_and_says_how_far_it_is()
    {
        let job = Job::begin(&egui::Context::default(), |progress| {
            progress.total.store(4, Ordering::Relaxed);
            progress.done.store(1, Ordering::Relaxed);
            while !progress.is_cancelled.load(Ordering::Relaxed)
            {
                std::thread::sleep(Duration::from_millis(2));
            }
            return Ok(7);
        });
        let begun = Instant::now();
        let is_in_time = || return begun.elapsed() < Duration::from_secs(20);
        while job.part_done() < 0.25 && is_in_time()
        {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!((job.part_done() - 0.25).abs() < 0.001);
        assert!(job.take().is_none(), "it is not done before it is told to stop");
        job.stop();
        let mut answer = None;
        while answer.is_none() && is_in_time()
        {
            answer = job.take();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(answer.expect("it answers").expect("with a number"), 7);
    }
}
