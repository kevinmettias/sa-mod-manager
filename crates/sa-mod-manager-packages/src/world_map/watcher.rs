#![cfg_attr(not(test), allow(dead_code))]
//! The save watcher: polls the watched save roots and the save-set object
//! store, emitting a settled change only after the write debounce.

use crate::prelude::*;

/// The default write-settling debounce, about one second.
pub(crate) const SAVE_WATCH_DEBOUNCE: Duration = Duration::from_secs(1);

/// One settled change set under the watched roots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveChange
{
    pub changed_paths: Vec<PathBuf>,
}

type Signature = BTreeMap<PathBuf, (u64, u128)>;

/// Watches save roots and reports settled changes no faster than the debounce.
/// A root is a folder with everything below it, or one file.
pub struct SaveWatcher
{
    roots: Vec<PathBuf>,
    debounce: Duration,
    observed: Signature,
    emitted: Signature,
    pending_since: Option<Instant>,
}

impl SaveWatcher
{
    /// Watch the roots with the one-second debounce.
    pub fn new(roots: Vec<PathBuf>) -> Result<Self, AppError>
    {
        return Self::with_debounce(roots, SAVE_WATCH_DEBOUNCE);
    }

    /// Watch the roots with an explicit debounce.
    pub(crate) fn with_debounce(roots: Vec<PathBuf>, debounce: Duration) -> Result<Self, AppError>
    {
        let observed = scan_signatures(&roots)?;
        let emitted = observed.clone();
        return Ok(Self {
            roots,
            debounce,
            observed,
            emitted,
            pending_since: None,
        });
    }

    /// Poll the watched roots; changes are emitted only after they settle for
    /// the debounce interval.
    pub fn poll(&mut self) -> Result<Option<SaveChange>, AppError>
    {
        return self.poll_at(Instant::now());
    }

    /// The same at a moment the caller names, so that a test needs no waiting.
    pub(super) fn poll_at(&mut self, now: Instant) -> Result<Option<SaveChange>, AppError>
    {
        let current = scan_signatures(&self.roots)?;
        if current != self.observed
        {
            self.observed = current;
            self.pending_since = Some(now);
        }
        let Some(started) = self.pending_since else
        {
            return Ok(None);
        };
        if now.saturating_duration_since(started) < self.debounce
        {
            return Ok(None);
        }
        let mut changed_paths = Vec::new();
        for path in self.observed.keys().chain(self.emitted.keys())
        {
            if self.observed.get(path) != self.emitted.get(path) && !changed_paths.contains(path)
            {
                changed_paths.push(path.clone());
            }
        }
        changed_paths.sort();
        self.pending_since = None;
        if changed_paths.is_empty()
        {
            return Ok(None);
        }
        self.emitted = self.observed.clone();
        return Ok(Some(SaveChange { changed_paths }));
    }
}

fn scan_signatures(roots: &[PathBuf]) -> Result<Signature, AppError>
{
    let mut signatures = BTreeMap::new();
    for root in roots
    {
        if let Ok(metadata) = fs::metadata(root)
            && metadata.is_file()
        {
            signatures.insert(root.clone(), signature_of(&metadata));
            continue;
        }
        collect_signatures(root, &mut signatures)?;
    }
    return Ok(signatures);
}

fn collect_signatures(directory: &Path, signatures: &mut Signature) -> Result<(), AppError>
{
    if !directory.is_dir()
    {
        return Ok(());
    }
    let entries = fs::read_dir(directory)
        .with_context(|| format!("read watched save folder {}", directory.display()))?;
    for entry in entries
    {
        let entry = entry.with_context(|| format!("read watched save folder {}", directory.display()))?;
        let path = entry.path();
        let metadata = entry
            .metadata()
            .with_context(|| format!("metadata {}", path.display()))?;
        if metadata.is_dir()
        {
            collect_signatures(&path, signatures)?;
            continue;
        }
        signatures.insert(path, signature_of(&metadata));
    }
    return Ok(());
}

/// A file's length and the time it was last written.
fn signature_of(metadata: &fs::Metadata) -> (u64, u128)
{
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_nanos());
    return (metadata.len(), modified);
}
