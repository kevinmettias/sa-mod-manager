use crate::prelude::*;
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

static CACHE: OnceLock<Mutex<Option<CacheState>>> = OnceLock::new();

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
        {
            return Ok(entry.hash.clone());
        }
    }

    let hash = sha256_file(path)?;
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
            },
        );
        state.dirty = true;
    }
    return Ok(hash);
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
        fs::create_dir_all(&root).expect("create fixture");
        let file = root.join("payload.bin");
        fs::write(&file, b"one").expect("write fixture");
        let first = cached_content_hash(&root, &file).expect("hash");
        let second = cached_content_hash(&root, &file).expect("hash");
        assert_eq!(first, second);

        // A content change with a different size must invalidate the entry.
        fs::write(&file, b"changed").expect("rewrite fixture");
        let third = cached_content_hash(&root, &file).expect("hash");
        assert_ne!(first, third);

        flush_hash_cache(&root).expect("flush");
        assert!(cache_path(&root).is_file());
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
