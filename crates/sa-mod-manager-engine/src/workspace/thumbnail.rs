// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Candidate-filename weights, highest first, plus a directory bonus.
const SCORE_PREVIEW: u32 = 40;
const SCORE_THUMBNAIL: u32 = 35;
const SCORE_SCREENSHOT: u32 = 30;
const SCORE_SCREEN: u32 = 20;
const SCORE_LOGO: u32 = 18;
const SCORE_BANNER: u32 = 15;
const SCORE_COVER: u32 = 15;
const SCORE_IMAGE_DIRECTORY: u32 = 12;
/// A cached name embeds this many hash characters.
const SHORT_HASH_CHARS: usize = 8;
const BYTES_PER_MIB: u64 = 1024 * 1024;
/// `sha256:` plus a 64-character hex digest.
const SHA256_LABELED_HEX_BYTES: usize = 71;
use image::ImageFormat;
use sha2::{Digest, Sha256};
use std::io::Cursor;

const MAX_THUMBNAIL_SOURCE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_THUMBNAIL_EDGE: u32 = 512;
const MAX_DECODE_EDGE: u32 = 8192;

/// A normalized image decoded for egui. The UI turns this into a texture; the
/// cache always stores PNG so rendering never depends on the original format.
pub struct DecodedImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Pick an image shipped inside a package. `modinfo.ini`-style screenshots win;
/// then conventional preview/thumbnail names and folders.
pub(crate) fn find_thumbnail_candidate(
    source_root: &Path,
    metadata: &[PackageMetadata],
) -> Option<PathBuf>
{
    for entry in metadata
    {
        let Some(screenshot) = entry.screenshot.as_deref()
        else
        {
            continue;
        };
        let parent = entry
            .source
            .rsplit_once('/')
            .map(|(parent, _)| parent)
            .unwrap_or("");
        let path = source_root.join(parent).join(screenshot);
        if is_supported_image(&path) && path.is_file()
        {
            return Some(path);
        }
    }
    let files = collect_files_recursive(source_root).ok()?;
    let mut best: Option<(u32, PathBuf)> = None;
    for path in files
    {
        if !is_supported_image(&path)
        {
            continue;
        }
        let Ok(metadata) = fs::metadata(&path)
        else
        {
            continue;
        };
        if metadata.len() == 0 || metadata.len() > MAX_THUMBNAIL_SOURCE_BYTES
        {
            continue;
        }
        let score = image_name_score(&path);
        if score == 0
        {
            continue;
        }
        if best.as_ref().is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((score, path));
        }
    }
    return best.map(|(_, path)| path);
}

fn image_name_score(path: &Path) -> u32
{
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let parent = path
        .parent()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut score: u32 = 1;
    for (needle, weight) in [
        ("preview", SCORE_PREVIEW),
        ("thumbnail", SCORE_THUMBNAIL),
        ("screenshot", SCORE_SCREENSHOT),
        ("screen", SCORE_SCREEN),
        ("logo", SCORE_LOGO),
        ("banner", SCORE_BANNER),
        ("cover", SCORE_COVER),
    ]
    {
        if name.contains(needle)
        {
            score = score.saturating_add(weight);
        }
    }
    if matches!(
        parent.as_str(),
        "screenshot" | "screenshots" | "preview" | "previews" | "images" | "image"
    )
    {
        score = score.saturating_add(SCORE_IMAGE_DIRECTORY);
    }
    return score;
}

pub(crate) fn is_supported_image(path: &Path) -> bool
{
    // extension-vocabulary: allow: generic image formats the host thumbnailer supports
    return matches!(
        path.extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "png" | "jpg" | "jpeg"
    );
}

/// Cache a normalized PNG thumbnail under `state/cache/thumbnails`. The file
/// name embeds a short content hash, so replacing a source image cannot leave a
/// stale texture behind.
/// One thumbnail to cache: where the cache lives, the mod it belongs to, the
/// image bytes, and where they came from.
pub(crate) struct ThumbnailRequest<'a>
{
    pub state_root: &'a Path,
    pub mod_id: &'a str,
    pub bytes: &'a [u8],
    pub(crate) origin_url: Option<&'a str>,
    pub source: &'a str,
}

pub(crate) fn cache_thumbnail(
    request: ThumbnailRequest<'_>,
) -> Result<DisplayThumbnail, AppError>
{
    let ThumbnailRequest {
        state_root,
        mod_id,
        bytes,
        origin_url,
        source,
    } = request;
    if bytes.len() as u64 > MAX_THUMBNAIL_SOURCE_BYTES
    {
        return Err(AppError::Usage(format!(
            "thumbnail for `{mod_id}` is larger than {} MiB",
            MAX_THUMBNAIL_SOURCE_BYTES / BYTES_PER_MIB
        )));
    }
    let decoded = decode_image_bytes(bytes)?;
    let dynamic = image::RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba)
        .ok_or_else(|| AppError::Usage("thumbnail pixels are incomplete".to_string()))?;
    let normalized = image::DynamicImage::ImageRgba8(dynamic).thumbnail(
        MAX_THUMBNAIL_EDGE,
        MAX_THUMBNAIL_EDGE,
    );
    let width = normalized.width();
    let height = normalized.height();
    let mut encoded: Vec<u8> = Vec::new();
    normalized
        .write_to(&mut Cursor::new(&mut encoded), ImageFormat::Png)
        .map_err(|err| AppError::Usage(format!("encode thumbnail for `{mod_id}`: {err}")))?;
    let hash = sha256_file_bytes(bytes);
    let short = hash
        .strip_prefix("sha256:")
        .unwrap_or(&hash)
        .chars()
        .take(SHORT_HASH_CHARS)
        .collect::<String>();
    let relative = format!("cache/thumbnails/{}-{short}.png", safe_name(mod_id));
    let native_relative = relative.replace('/', "\\");
    let path = state_root.join(native_relative);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("create thumbnail directory {}", parent.display()))?;
    }
    write_bytes_atomic(&path, &encoded)
        .with_context(|| format!("write thumbnail {}", path.display()))?;
    return Ok(DisplayThumbnail {
        file: relative,
        width,
        height,
        origin_url: origin_url.map(str::to_string),
        source: source.to_string(),
        source_path: None,
    });
}

fn sha256_file_bytes(bytes: &[u8]) -> String
{
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(SHA256_LABELED_HEX_BYTES);
    hex.push_str("sha256:");
    for byte in digest
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return hex;
}

pub(crate) fn cache_thumbnail_from_file(
    state_root: &Path,
    mod_id: &str,
    source_path: &Path,
    source: &str,
) -> Result<DisplayThumbnail, AppError>
{
    let metadata = fs::metadata(source_path)
        .with_context(|| format!("read thumbnail metadata {}", source_path.display()))?;
    if metadata.len() > MAX_THUMBNAIL_SOURCE_BYTES
    {
        return Err(AppError::Usage(format!(
            "thumbnail source {} is larger than {} MiB",
            source_path.display(),
            MAX_THUMBNAIL_SOURCE_BYTES / BYTES_PER_MIB
        )));
    }
    let bytes = fs::read(source_path)
        .with_context(|| format!("read thumbnail source {}", source_path.display()))?;
    let mut thumbnail = cache_thumbnail(ThumbnailRequest {
        state_root,
        mod_id,
        bytes: &bytes,
        origin_url: None,
        source,
    })?;
    thumbnail.source_path = Some(source_path.display().to_string());
    return Ok(thumbnail);
}

/// Resolve a record's relative cache path to an absolute path.
pub fn thumbnail_path(state_root: &Path, thumbnail: &DisplayThumbnail) -> PathBuf
{
    let native_file = thumbnail.file.replace('/', "\\");
    return state_root.join(native_file);
}

pub fn decode_image_file(path: &Path) -> Result<DecodedImage, AppError>
{
    let bytes = fs::read(path).with_context(|| format!("read image {}", path.display()))?;
    return decode_image_bytes(&bytes);
}

/// The dots of a picture: PNG, JPEG, BMP, or a texture that is packed the usual way.
pub fn decode_image_bytes(bytes: &[u8]) -> Result<DecodedImage, AppError>
{
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|err| AppError::Usage(format!("read image format: {err}")))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DECODE_EDGE);
    limits.max_image_height = Some(MAX_DECODE_EDGE);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|err| AppError::Usage(format!("decode image: {err}")))?;
    let rgba = decoded.to_rgba8();
    return Ok(DecodedImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the image under judgment is what these name.
    const SAMPLE_IMAGE_EDGE: u32 = 64;
    const SAMPLE_ALPHA: u8 = 32;
    const SAMPLE_OPAQUE: u8 = 255;

    #[test]
    fn finds_a_conventional_preview_image()
    {
        let root = test_fixture("find_preview");
        fs::create_dir_all(root.join("screenshots")).fixture("create screenshots");
        let image = root.join("screenshots").join("preview.png");
        write_tiny_png(&image);
        let found = find_thumbnail_candidate(&root, &[]).fixture("candidate");
        assert_eq!(found, image);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn caches_a_resized_png_and_decodes_it()
    {
        let root = test_fixture("cache");
        let source = root.join("preview.png");
        write_tiny_png(&source);
        let thumbnail = cache_thumbnail_from_file(&root, "mod one", &source, "package")
            .fixture("cache thumbnail");
        assert!(thumbnail.file.starts_with("cache/thumbnails/"));
        assert!(thumbnail.width <= MAX_THUMBNAIL_EDGE && thumbnail.height <= MAX_THUMBNAIL_EDGE);
        let thumbnail_path_value = thumbnail_path(&root, &thumbnail);
        let decoded = decode_image_file(&thumbnail_path_value).fixture("decode");
        assert_eq!((decoded.width, decoded.height), (thumbnail.width, thumbnail.height));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn rejects_corrupt_images()
    {
        let root = test_fixture("corrupt");
        let error = cache_thumbnail(ThumbnailRequest {
            state_root: &root,
            mod_id: "bad",
            bytes: b"not an image",
            origin_url: None,
            source: "package",
        })
            .expect_err("corrupt image");
        assert!(error.to_string().contains("image"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn write_tiny_png(path: &Path)
    {
        let image = image::RgbaImage::from_fn(SAMPLE_IMAGE_EDGE, SAMPLE_IMAGE_EDGE, |x_coordinate, y_coordinate| {
            image::Rgba([x_coordinate as u8, y_coordinate as u8, SAMPLE_ALPHA, SAMPLE_OPAQUE])
        });
        image.save_with_format(path, ImageFormat::Png).fixture("write png");
    }

    fn test_fixture(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-thumbnail-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).fixture("remove old fixture");
        }
        fs::create_dir_all(&root).fixture("create fixture");
        return root;
    }
}
