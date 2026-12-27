// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// An hour of file-age skew for the cache fixture.
#[cfg(test)]
const SECONDS_PER_HOUR: u64 = 3600;
use std::sync::{Mutex, OnceLock};

/// Size+mtime→SHA-256 cache so an unchanged 12 GB profile does not re-hash both
/// sides of every file on the next run. Correctness is guaranteed by the stat
/// check before a cached hash is trusted; the hash is only an optimization.
#[derive(Clone, Serialize, Deserialize)]
struct CacheEntry
{
    size: u64,
    mtime_ns: u64,
    hash: String,
    /// When the stat behind this entry was taken. An entry written before this
    /// field existed reads as 0 and is never trusted, only re-hashed.
    #[serde(default)]
    recorded_ns: u64,
}

/// File timestamps advance in ticks (about 1-16 ms on NTFS, 10 ms on exFAT,
/// 2 s on FAT32). A same-size rewrite inside the tick of an earlier write keeps
/// the size and mtime this cache keys on, so an entry is trusted only when the
/// file's mtime was already older than this when the entry was recorded: any
/// later write then necessarily carries a newer mtime. This is git's rule for
/// "racily clean" index entries.
const RACY_WINDOW_NS: u64 = 2_000_000_000;

/// SHA-256 of a file, served from the cache when its size and mtime match.
pub(crate) fn cached_content_hash(game_root: &Path, path: &Path) -> Result<String, AppError>
{
    let metadata = fs::metadata(path)
        .with_context(|| format!("metadata {}", path.display()))?;
    let size = metadata.len();
    let mtime_ns = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    // Taken with the stat, before hashing: the entry vouches for the file as
    // it was at this moment.
    let recorded_ns = now_ns();
    let key = path.display().to_string();

    {
        let mut guard = cache_lock()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ensure_loaded(&mut guard, game_root);
        if let Some(state) = guard.as_ref()
            && let Some(entry) = state.entries.get(&key)
            && entry.size == size
            && entry.mtime_ns == mtime_ns
            && is_settled(entry.mtime_ns, entry.recorded_ns)
        {
            return Ok(entry.hash.clone());
        }
    }

    let hash = sha256_file(path)?;
    if !is_settled(mtime_ns, recorded_ns)
    {
        // Too recent to vouch for: hash it every time until it settles.
        return Ok(hash);
    }
    let mut guard = cache_lock()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    ensure_loaded(&mut guard, game_root);
    if let Some(state) = guard.as_mut()
    {
        state.entries.insert(
            key,
            CacheEntry {
                size,
                mtime_ns,
                hash: hash.clone(),
                recorded_ns,
            },
        );
        state.dirty = true;
    }
    return Ok(hash);
}

fn now_ns() -> u64
{
    return std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
}

#[derive(Serialize, Deserialize, Default)]
struct CacheFile
{
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: BTreeMap<String, CacheEntry>,
}

struct CacheState
{
    game_root: PathBuf,
    entries: BTreeMap<String, CacheEntry>,
    dirty: bool,
}

// scope: allow: the hash cache is a process-wide memo of file digests, replaced only under its own lock
static CACHE: OnceLock<Mutex<Option<CacheState>>> = OnceLock::new();

fn is_settled(mtime_ns: u64, recorded_ns: u64) -> bool
{
    return mtime_ns != 0 && recorded_ns >= mtime_ns.saturating_add(RACY_WINDOW_NS);
}

/// Persist the cache when it changed. Called after a materialize/install so a
/// crash mid-run cannot leave a half-written cache (atomic write handles that).
pub(crate) fn flush_hash_cache(game_root: &Path) -> Result<(), AppError>
{
    let mut guard = cache_lock()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    ensure_loaded(&mut guard, game_root);
    let Some(state) = guard.as_mut() else {
        return Ok(());
    };
    if !state.dirty
    {
        return Ok(());
    }
    persist_state(state)?;
    state.dirty = false;
    return Ok(());
}

fn cache_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root)
        .join("cache")
        .join("hashes.json");
}

fn cache_lock() -> &'static Mutex<Option<CacheState>>
{
    return CACHE.get_or_init(|| Mutex::new(None));
}

fn persist_state(state: &CacheState) -> Result<(), AppError>
{
    let file = CacheFile {
        version: 1,
        entries: state.entries.clone(),
    };
    let text = serde_json::to_string_pretty(&file)
        .map_err(|err| AppError::Tool(format!("serialize hash cache: {err}")))?;
    write_text_atomic(&cache_path(&state.game_root), &format!("{text}\n"))?;
    return Ok(());
}

fn ensure_loaded(guard: &mut Option<CacheState>, game_root: &Path)
{
    if let Some(state) = guard.as_ref()
        && state.game_root == game_root
    {
        return;
    }
    // Switching between game roots within one process: flush the previous
    // root's dirty entries before replacing the cache state.
    if let Some(state) = guard.as_ref()
        && state.dirty
        && let Err(err) = persist_state(state)
    {
        log_warn!("could not flush hash cache for {}: {err}", state.game_root.display());
    }
    let entries = fs::read_to_string(cache_path(game_root))
        .ok()
        .and_then(|text| serde_json::from_str::<CacheFile>(&text).ok())
        .map(|file| file.entries)
        .unwrap_or_default();
    *guard = Some(CacheState {
        game_root: game_root.to_path_buf(),
        entries,
        dirty: false,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn cached_hash_tracks_size_and_mtime_changes()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-hashcache-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let file = root.join("payload.bin");
        // Only a file whose mtime has is_settled is cached, so age the fixture.
        let age = |path: &Path| {
            fs::File::options()
                .write(true)
                .open(path)
                .fixture("open fixture")
                .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(SECONDS_PER_HOUR))
                .fixture("age fixture");
        };
        fs::write(&file, b"one").fixture("write fixture");
        age(&file);
        let first = cached_content_hash(&root, &file).fixture("hash");
        let second = cached_content_hash(&root, &file).fixture("hash");
        assert_eq!(first, second);

        // A content change with a different size must invalidate the entry.
        fs::write(&file, b"changed").fixture("rewrite fixture");
        age(&file);
        let third = cached_content_hash(&root, &file).fixture("hash");
        assert_ne!(first, third);

        flush_hash_cache(&root).fixture("flush");
        assert!(cache_path(&root).is_file());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_same_size_rewrite_within_one_timestamp_tick_is_not_served_stale()
    {
        // File timestamps advance in ticks (about 1-16 ms on NTFS, 2 s on
        // FAT32). A same-size rewrite inside the tick of the hashed write
        // keeps the size and mtime the cache keyed on; the copy engine then
        // treats a different file as identical and a later mod does not win.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-hashcache-racy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let file = root.join("settings.ini");
        fs::write(&file, b"AAAA").fixture("write fixture");
        let first = cached_content_hash(&root, &file).fixture("hash");
        let tick = fs::metadata(&file).fixture("stat").modified().fixture("mtime");

        fs::write(&file, b"BBBB").fixture("rewrite fixture");
        fs::File::options()
            .write(true)
            .open(&file)
            .fixture("open fixture")
            .set_modified(tick)
            .fixture("keep the same timestamp tick");

        let second = cached_content_hash(&root, &file).fixture("hash");
        assert_ne!(first, second, "the rewritten bytes are hashed, not the cached ones");
        assert_eq!(second, sha256_file(&file).fixture("hash directly"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
