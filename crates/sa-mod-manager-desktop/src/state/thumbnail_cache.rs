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

/// How many thumbnails wait for the workers at most. A long list asks for every picture at
/// once; holding the requests to a few means a game that starts keeps the processors, as
/// only a handful are left to do.
const MOST_PENDING: usize = 4;

/// How long thumbnail textures are kept after none of them was asked for.
const KEEP_UNUSED: Duration = Duration::from_secs(30);

/// How the decoded thumbnails are kept on the graphics card. The scaled ones are lossy, like
/// the compressed map tiles, and chosen by `SA_MOD_MANAGER_THUMBNAIL_STORAGE` or by
/// `--view thumbnails=<name>` so their quality and memory can be compared.
pub(crate) trait ThumbnailStorageStrategy: Send + Sync
{
    /// Its name, for the settings and for telling the strategies apart.
    fn id(&self) -> &'static str;

    /// The longest side a kept thumbnail may have, in pixels. One that is larger is
    /// halved until it fits.
    fn limit(&self) -> usize;

    /// The picture as this strategy keeps it.
    fn prepare(&self, image: egui::ColorImage) -> egui::ColorImage
    {
        let limit = self.limit();
        let mut image = image;
        while image.width().max(image.height()) > limit.max(1)
        {
            image = halve(image);
        }
        return image;
    }
}

/// The full normalized thumbnail, up to 512 pixels a side: the pixels as they are.
pub(crate) struct FullThumbnails;

impl ThumbnailStorageStrategy for FullThumbnails
{
    fn id(&self) -> &'static str
    {
        return "full";
    }

    fn limit(&self) -> usize
    {
        return 512;
    }
}

/// Halved thumbnails, up to 256 pixels a side: four times less memory, still sharp where a
/// row or the overview shows them.
pub(crate) struct HalfThumbnails;

impl ThumbnailStorageStrategy for HalfThumbnails
{
    fn id(&self) -> &'static str
    {
        return "half";
    }

    fn limit(&self) -> usize
    {
        return 256;
    }
}

/// Quartered thumbnails, up to 128 pixels a side: sixteen times less memory, softer where
/// one is shown large.
pub(crate) struct QuarterThumbnails;

impl ThumbnailStorageStrategy for QuarterThumbnails
{
    fn id(&self) -> &'static str
    {
        return "quarter";
    }

    fn limit(&self) -> usize
    {
        return 128;
    }
}

/// The strategy of this name, or none when there is none.
pub(crate) fn thumbnail_strategy_by_name(name: &str) -> Option<Arc<dyn ThumbnailStorageStrategy>>
{
    return match name.trim().to_ascii_lowercase().as_str()
    {
        "full" | "lossless" | "none" => Some(Arc::new(FullThumbnails)),
        "half" | "near-lossless" => Some(Arc::new(HalfThumbnails)),
        "quarter" | "small" | "fast" => Some(Arc::new(QuarterThumbnails)),
        _ => None,
    };
}

/// The strategy the environment asks for, and the full one when it asks for none.
pub(crate) fn thumbnail_strategy_from_environment() -> Arc<dyn ThumbnailStorageStrategy>
{
    let chosen = std::env::var("SA_MOD_MANAGER_THUMBNAIL_STORAGE").ok().and_then(|name| return thumbnail_strategy_by_name(&name));
    return chosen.unwrap_or_else(|| return Arc::new(FullThumbnails));
}

/// One half-size picture: each pixel the average of the two by two block it stands for,
/// clipped at the sides when there are odd pixels left. The colours are premultiplied, so
/// averaging them keeps the edges of a see-through picture clean.
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn halve(image: egui::ColorImage) -> egui::ColorImage
{
    let [width, height] = image.size;
    let [new_width, new_height] = [width.div_ceil(2).max(1), height.div_ceil(2).max(1)];
    let mut pixels = Vec::with_capacity(new_width.saturating_mul(new_height));
    for row in 0..new_height
    {
        for column in 0..new_width
        {
            let mut sum = [0_u32; 4];
            let mut count = 0_u32;
            for down in 0..2
            {
                for across in 0..2
                {
                    let x = (column * 2 + across).min(width.saturating_sub(1));
                    let y = (row * 2 + down).min(height.saturating_sub(1));
                    let pixel = image.pixels.get(y * width + x).copied().unwrap_or_default().to_array();
                    for (add, value) in sum.iter_mut().zip(pixel)
                    {
                        *add += u32::from(value);
                    }
                    count += 1;
                }
            }
            let [r, g, b, a] = sum.map(|total| return u8::try_from(total / count.max(1)).unwrap_or(u8::MAX));
            pixels.push(egui::Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    return egui::ColorImage { size: [new_width, new_height], pixels };
}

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
    strategy: Arc<dyn ThumbnailStorageStrategy>,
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

pub(crate) struct ThumbnailCache
{
    entries: BTreeMap<PathBuf, ThumbnailEntry>,
    workers: Option<ThumbWorkers>,
    finished: Option<Receiver<LoadedThumb>>,
    /// How many thumbnails are with the workers, or waiting for them.
    pending: usize,
    /// When a thumbnail was asked for last.
    last_used: Option<Instant>,
    strategy: Arc<dyn ThumbnailStorageStrategy>,
}

impl Default for ThumbnailCache
{
    fn default() -> Self
    {
        return Self { entries: BTreeMap::new(), workers: None, finished: None, pending: 0, last_used: None, strategy: thumbnail_strategy_from_environment() };
    }
}

impl ThumbnailCache
{
    /// Thumbnails kept by the strategy of this name (`full`, `half` or `quarter`).
    pub(crate) fn with_strategy(id: &str) -> Result<Self, String>
    {
        let strategy = thumbnail_strategy_by_name(id).ok_or_else(|| return format!("there is no thumbnail storage called `{id}`"))?;
        return Ok(Self { strategy, ..Self::default() });
    }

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
        self.last_used = Some(Instant::now());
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
            // A thumbnail not seen before waits for a worker to have room rather than taking
            // a place in a long queue; the caller asks again next frame.
            if !self.entries.contains_key(path) && self.pending >= MOST_PENDING
            {
                return None;
            }
            let modified = fs::metadata(path).ok().and_then(|metadata| return metadata.modified().ok());
            let is_same = self.entries.get(path).is_some_and(|entry| return entry.modified == modified);
            if is_same
            {
                if let Some(entry) = self.entries.get_mut(path)
                {
                    entry.checked = Some(now);
                }
            }
            else if self.pending < MOST_PENDING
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
                        let image = decode_thumb(&job.path, &job.strategy);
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
        let job = ThumbJob { path: path.to_path_buf(), modified, context: ctx.clone(), strategy: Arc::clone(&self.strategy) };
        if let Some(workers) = &self.workers && workers.jobs.send(job).is_ok()
        {
            self.pending = self.pending.saturating_add(1);
            return;
        }
        // No worker took it: the picture is read here rather than never.
        let image = decode_thumb(path, &self.strategy);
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
            self.pending = self.pending.saturating_sub(1);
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

    /// Let go of every thumbnail after none was asked for a while: another page is open or
    /// the window is hidden behind the game, and the pictures are read again when they are
    /// wanted.
    pub(crate) fn let_go_unused(&mut self)
    {
        if self.last_used.is_some_and(|used| return used.elapsed() >= KEEP_UNUSED)
        {
            self.entries.clear();
            self.last_used = None;
        }
    }
}

/// Decode one thumbnail file into the picture egui takes, as the strategy keeps it.
fn decode_thumb(path: &Path, strategy: &Arc<dyn ThumbnailStorageStrategy>) -> Option<egui::ColorImage>
{
    let decoded = decode_image_file(path).ok()?;
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [decoded.width as usize, decoded.height as usize],
        &decoded.rgba,
    );
    return Some(strategy.prepare(image));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    #[allow(clippy::arithmetic_side_effects, clippy::cast_precision_loss)]
    fn the_thumbnail_strategies_trade_memory_for_sharpness()
    {
        let [width, height] = [512_usize, 288];
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height
        {
            for x in 0..width
            {
                let wave = ((x as f32 * 0.05).sin() * (y as f32 * 0.07).cos() * 0.5 + 0.5);
                let r = (40.0 + 180.0 * wave).clamp(0.0, 255.0) as u8;
                let g = (60.0 + 120.0 * (x as f32 / width as f32)).clamp(0.0, 255.0) as u8;
                let b = (80.0 + 100.0 * (y as f32 / height as f32)).clamp(0.0, 255.0) as u8;
                pixels.push(egui::Color32::from_rgb(r, g, b));
            }
        }
        let original = egui::ColorImage { size: [width, height], pixels };
        let full_bytes = width * height * 4;
        let mut previous_bytes = usize::MAX;
        for strategy in [Arc::new(FullThumbnails) as Arc<dyn ThumbnailStorageStrategy>, Arc::new(HalfThumbnails), Arc::new(QuarterThumbnails)]
        {
            let prepared = strategy.prepare(original.clone());
            let bytes = prepared.width() * prepared.height() * 4;
            assert!(prepared.width().max(prepared.height()) <= strategy.limit());
            assert!(bytes <= full_bytes && bytes <= previous_bytes, "each step is smaller");
            if strategy.id() == FullThumbnails.id()
            {
                assert_eq!(prepared.size, original.size, "the full strategy keeps the picture as it is");
            }
            eprintln!("{}: {}x{}, {} bytes", strategy.id(), prepared.width(), prepared.height(), bytes);
            previous_bytes = bytes;
        }
        assert_eq!(HalfThumbnails.prepare(original.clone()).size, [256, 144], "four times fewer pixels");
        assert_eq!(QuarterThumbnails.prepare(original).size, [128, 72], "sixteen times fewer pixels");
        for name in ["full", "lossless", "half", "near-lossless", "quarter", "small", "fast"]
        {
            assert!(thumbnail_strategy_by_name(name).is_some(), "{name}");
        }
        assert!(thumbnail_strategy_by_name("none-such").is_none());
    }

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
        cache.last_used = Instant::now().checked_sub(KEEP_UNUSED.saturating_mul(2));
        cache.let_go_unused();
        assert!(cache.entries.is_empty(), "a picture not asked for a while is let go");
    }
}
