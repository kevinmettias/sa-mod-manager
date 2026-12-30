// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;
use eframe::egui;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How often a thumbnail file is looked at again to see whether it changed. Reading it
/// once a frame for every row is a syscall each, and a thumbnail that changes is rare.
const CHECK_EVERY: Duration = Duration::from_secs(2);

/// How many thumbnails are decoded at once. They are only pictures in a list, and a game
/// can be running beside the window.
const WORKERS: usize = 2;

struct ThumbnailEntry
{
    modified: Option<SystemTime>,
    /// When the file was last looked at.
    checked: Option<Instant>,
    texture: Option<egui::TextureHandle>,
    /// The picture is being decoded on a worker thread.
    is_loading: bool,
}

/// One thumbnail for a worker thread to decode.
struct ThumbJob
{
    path: PathBuf,
    modified: Option<SystemTime>,
    context: egui::Context,
}

/// A thumbnail a worker thread has decoded, or `None` when it could not be read.
struct LoadedThumb
{
    path: PathBuf,
    modified: Option<SystemTime>,
    image: Option<egui::ColorImage>,
}

struct ThumbWorkers
{
    jobs: Sender<ThumbJob>,
}

#[derive(Default)]
pub(crate) struct ThumbnailCache
{
    entries: BTreeMap<PathBuf, ThumbnailEntry>,
    workers: Option<ThumbWorkers>,
    finished: Option<Receiver<LoadedThumb>>,
}

impl ThumbnailCache
{
    /// Decode a normalized cache image once and keep the texture until the file
    /// changes. Decode failures are remembered so a corrupt image is not retried
    /// every frame. Decoding happens on worker threads; until a picture is ready
    /// the caller gets none and draws as it would for one that has no thumbnail.
    pub(crate) fn get_or_load(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
    ) -> Option<&egui::TextureHandle>
    {
        self.take_finished(ctx);
        let now = Instant::now();
        let is_due = match self.entries.get(path)
        {
            None => true,
            Some(entry) if entry.is_loading => false,
            Some(entry) => entry.checked.is_none_or(|checked| return now.duration_since(checked) >= CHECK_EVERY),
        };
        if is_due
        {
            let modified = fs::metadata(path).ok().and_then(|metadata| return metadata.modified().ok());
            let is_same = self.entries.get(path).is_some_and(|entry| return entry.modified == modified);
            if is_same
            {
                if let Some(entry) = self.entries.get_mut(path)
                {
                    entry.checked = Some(now);
                }
            }
            else
            {
                self.start_load(ctx, path, modified);
            }
        }
        return self.entries.get(path).and_then(|entry| return entry.texture.as_ref());
    }

    /// Start a worker on a thumbnail that changed or was not seen before. A file that is
    /// not there, or changed, loses the texture it had.
    fn start_load(&mut self, ctx: &egui::Context, path: &Path, modified: Option<SystemTime>)
    {
        let entry = ThumbnailEntry { modified, checked: Some(Instant::now()), texture: None, is_loading: modified.is_some() };
        let will_load = entry.is_loading;
        self.entries.insert(path.to_path_buf(), entry);
        if !will_load
        {
            return;
        }
        if self.workers.is_none()
        {
            let (jobs, asked) = channel::<ThumbJob>();
            let (report, finished) = channel::<LoadedThumb>();
            let asked = Arc::new(Mutex::new(asked));
            for _ in 0..WORKERS
            {
                let asked = Arc::clone(&asked);
                let report = report.clone();
                drop(std::thread::Builder::new().name("thumbnail".to_string()).spawn(move || {
                    loop
                    {
                        let job = {
                            let asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
                            asked.recv()
                        };
                        let Ok(job) = job else
                        {
                            return;
                        };
                        let image = decode_thumb(&job.path);
                        if report.send(LoadedThumb { path: job.path, modified: job.modified, image }).is_err()
                        {
                            return;
                        }
                        job.context.request_repaint();
                    }
                }));
            }
            self.workers = Some(ThumbWorkers { jobs });
            self.finished = Some(finished);
        }
        let job = ThumbJob { path: path.to_path_buf(), modified, context: ctx.clone() };
        if let Some(workers) = &self.workers && workers.jobs.send(job).is_ok()
        {
            return;
        }
        // No worker took it: the picture is read here rather than never.
        let image = decode_thumb(path);
        if let Some(entry) = self.entries.get_mut(path)
        {
            entry.is_loading = false;
            entry.texture = image.map(|image| return ctx.load_texture(format!("thumbnail:{}", path.display()), image, egui::TextureOptions::LINEAR));
        }
    }

    /// Put the thumbnails the workers finished into the cache.
    fn take_finished(&mut self, ctx: &egui::Context)
    {
        let Some(finished) = &self.finished else
        {
            return;
        };
        while let Ok(loaded) = finished.try_recv()
        {
            let Some(entry) = self.entries.get_mut(&loaded.path) else
            {
                continue;
            };
            if !entry.is_loading || entry.modified != loaded.modified
            {
                continue;
            }
            entry.is_loading = false;
            entry.checked = Some(Instant::now());
            entry.texture = loaded.image.map(|image| return ctx.load_texture(format!("thumbnail:{}", loaded.path.display()), image, egui::TextureOptions::LINEAR));
        }
    }

    /// Forget entries whose files disappeared, so a removed mod does not keep a
    /// GPU texture alive for the session.
    pub(crate) fn retain_existing(&mut self)
    {
        self.entries.retain(|path, _| path.is_file());
    }
}

/// Decode one thumbnail file into the picture egui takes.
fn decode_thumb(path: &Path) -> Option<egui::ColorImage>
{
    let decoded = decode_image_file(path).ok()?;
    return Some(egui::ColorImage::from_rgba_unmultiplied(
        [decoded.width as usize, decoded.height as usize],
        &decoded.rgba,
    ));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_thumbnail_is_decoded_beside_the_window_and_kept()
    {
        let path = std::env::temp_dir().join(format!("samm-thumbnail-test-{}.png", std::process::id()));
        let picture = image::RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 255]));
        picture.save(&path).expect("a picture on disk");
        let context = egui::Context::default();
        let mut cache = ThumbnailCache::default();
        assert!(cache.get_or_load(&context, &path).is_none(), "nothing waits for the decoder");
        let given_up = Instant::now() + Duration::from_secs(10);
        let mut loaded = false;
        while !loaded && Instant::now() < given_up
        {
            std::thread::sleep(Duration::from_millis(2));
            loaded = cache.get_or_load(&context, &path).is_some();
        }
        assert!(loaded, "the picture arrives a frame later");
        let first = cache.get_or_load(&context, &path).map(|texture| return texture.id());
        assert!(first.is_some());
        cache.retain_existing();
        assert!(cache.get_or_load(&context, &path).map(|texture| return texture.id()) == first, "the same picture stays while the file does");
        std::fs::remove_file(&path).expect("the test picture is removed");
        cache.retain_existing();
        assert!(cache.get_or_load(&context, &path).is_none());
    }
}
