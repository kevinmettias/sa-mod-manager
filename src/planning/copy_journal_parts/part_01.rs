use crate::prelude::*;
use std::io::Read;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Reused per-file read buffer size for streaming copy/hash. Bounds memory to
/// this regardless of file size (game `.img` archives are multi-GB).
const HASH_BUFFER_BYTES: usize = 64 * 1024;
const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
/// Cap on concurrent copy workers: file I/O saturates well before high thread
/// counts, so staying modest avoids disk thrashing.
const MAX_COPY_WORKERS: usize = 8;
#[cfg(test)]
const PARALLEL_COPY_TEST_FILE_COUNT: usize = 40;
#[cfg(test)]
const PARALLEL_COPY_TEST_NESTING_MODULUS: usize = 2;

/// A journal file shared across copy workers. Line writes and durability syncs
/// are serialized under the lock; the heavy byte-copying runs outside it.
type SharedJournal<'journal_file> = Mutex<&'journal_file mut fs::File>;

/// The path a file occupies inside an install root's target: a folder root
/// mirrors the file's relative path, while a single-file root keeps its file
/// name in the target directory. `single_file` is decided once per root so the
/// copy hot loop does not re-stat the source for every file.
pub(crate) fn install_root_relative(file: &Path, source: &Path, shape: RootShape) -> PathBuf
{
    if shape.is_single_file()
    {
        return file.file_name().map(PathBuf::from).unwrap_or_default();
    }
    return file.strip_prefix(source).unwrap_or(file).to_path_buf();
}

pub(crate) fn install_root_destination(
    file: &Path,
    source: &Path,
    target_root: &Path,
    single_file: RootShape,
) -> PathBuf
{
    let install_root_relative_value = install_root_relative(file, source, single_file);
    return target_root.join(install_root_relative_value);
}

#[derive(Clone, Copy)]
pub(crate) struct CopyPolicy<'a>
{
    /// Profile `skip_files` patterns, relative to the source root.
    pub(crate) skip: &'a [String],
    /// Destination-path glob → mod id that should win that file.
    pub(crate) winners: Option<&'a BTreeMap<String, String>>,
    /// What each claimed winner the run deploys provides (lowercased mod id →
    /// [`WinnerFiles`]). A claim decides only among a destination's providers,
    /// so it never suppresses a file its winner does not have. A winner missing
    /// here is one the run leaves out, and provides nothing.
    pub(crate) winner_provides: Option<&'a WinnerProvides>,
    /// The mod currently being copied.
    pub(crate) mod_id: &'a str,
}

#[derive(Clone, Copy)]
struct CopyFileContext<'paths, 'journal_file>
{
    source_abs: &'paths Path,
    target_root: &'paths Path,
    game_root: &'paths Path,
    backup_root: &'paths Path,
    journal: &'paths SharedJournal<'journal_file>,
    policy: Option<&'paths CopyPolicy<'paths>>,
}

struct CopyWorkerState<'a>
{
    files: &'a [PathBuf],
    next: &'a AtomicUsize,
    first_error: &'a Mutex<Option<AppError>>,
}
pub(super) fn apply_copy_tree_with_journal(
    source_abs: &Path,
    target_root: &Path,
    context: &mut CopyJournalContext,
) -> Result<(), AppError>
{
    return apply_copy_tree_with_journal_and_policy(source_abs, target_root, context, None);
}

/// Journaled tree copy with optional profile policy: skip patterns and
/// per-destination winners (the losing mod's copy of a file is skipped).
pub(super) fn apply_copy_tree_with_journal_and_policy(
    source_abs: &Path,
    target_root: &Path,
    context: &mut CopyJournalContext,
    policy: Option<&CopyPolicy<'_>>,
) -> Result<(), AppError>
{
    // A source tree with a symlink/junction could read from or write through a
    // path outside the package; refuse before any destination is prepared.
    ensure_no_reparse_points(source_abs)?;
    // A single-file install root (for example a root-level `.asi` like Spread
    // Fix) is not a tree: `read_dir` on it would fail with Windows os error 267.
    // Copy the file into the target directory under its own name instead.
    if source_abs.is_file()
    {
        return apply_single_file_with_journal(source_abs, target_root, context, policy);
    }
    let files = collect_files_recursive(source_abs)?;
    let game_root = context.game_root;
    let backup_root = context.backup_root;
    // Validate and create every distinct destination directory once, up front, so
    // the per-file hot loop below no longer canonicalizes the game root or
    // create_dir_all's a shared parent for each file. Validating here also fails
    // fast before any bytes are written if a destination would escape the root.
    prepare_destination_dirs(
        DestinationPlan { source_abs, target_root, files: &files },
        JournalContext { game_root, journal: &mut *context.journal },
    )?;
    let journal: SharedJournal = Mutex::new(&mut *context.journal);
    let copy_context = CopyFileContext {
        source_abs,
        target_root,
        game_root,
        backup_root,
        journal: &journal,
        policy,
    };

    let workers = worker_count(files.len());
    if workers <= 1
    {
        for file in &files
        {
            apply_copy_file(file, copy_context)?;
        }
        return Ok(());
    }

    // Files within one source tree have distinct destinations, so copying them
    // concurrently cannot race, and rollback (reverse-order, per distinct path)
    // stays correct regardless of the order their journal lines interleave.
    let next = AtomicUsize::new(0);
    let first_error: Mutex<Option<AppError>> = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..workers
        {
            scope.spawn(|| {
                copy_worker(
                    CopyWorkerState {
                        files: &files,
                        next: &next,
                        first_error: &first_error,
                    },
                    copy_context,
                );
            });
        }
    });
    return match first_error
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
    {
        Some(err) => Err(err),
        None => Ok(()),
    };
}

/// Journaled copy of a single-file install root. The configured target is a
/// directory; the file keeps its own name inside it (`source = "spreadfix.asi"`,
/// `target = "."` installs `<game>/spreadfix.asi`). Journaling, backup and hash
/// handling match the tree copy, so rollback treats it identically.
fn apply_single_file_with_journal(
    source_abs: &Path,
    target_root: &Path,
    context: &mut CopyJournalContext,
    policy: Option<&CopyPolicy<'_>>,
) -> Result<(), AppError>
{
    let name = source_abs.file_name().ok_or_else(|| {
        AppError::Usage(format!(
            "single-file install root has no file name: {}",
            source_abs.display()
        ))
    })?;
    let dest = install_root_destination(source_abs, source_abs, target_root, RootShape::SingleFile);
    if let Some(kind) = protected_file_kind(source_abs, context.game_root)
    {
        writeln!(
            context.journal,
            "{}={}|{}",
            kind.journal_prefix(),
            escape_value(&name.to_string_lossy()),
            escape_value(&dest.display().to_string())
        )?;
        log_warn!(
            "blocked {} file {}; {}",
            kind.label(),
            source_abs.display(),
            kind.remedy()
        );
        return Ok(());
    }
    if let Some(policy) = policy
        && should_skip_file(policy.skip, Path::new(name))
    {
        writeln!(
            context.journal,
            "skip_file={}",
            escape_value(&name.to_string_lossy())
        )?;
        log_debug!("skipped by profile skip_files: {}", name.to_string_lossy());
        return Ok(());
    }
    if let Some(policy) = policy
        && !destination_winner_allows(policy, &dest, context.game_root)
    {
        return Ok(());
    }
    // A repeated run over a single-file root (a root-level `.asi`, or an
    // adopted file already in place) must be as incremental as the tree path:
    // identical bytes are neither backed up nor rewritten.
    if destination_is_identical(source_abs, &dest, context.game_root)?
    {
        log_debug!("kept identical: {}", dest.display());
        return Ok(());
    }
    let canonical_game_root = context.game_root.canonicalize()?;
    prepare_contained_parent(&dest, &canonical_game_root, &mut *context.journal)?;
    let journal: SharedJournal = Mutex::new(&mut *context.journal);
    journal_destination_state(&dest, context.game_root, context.backup_root, &journal)?;
    sync_shared_journal(&journal)?;
    let copied_hash = copy_and_hash(source_abs, &dest)?;
    write_copy_line(&journal, source_abs, &dest, &copied_hash)?;
    return Ok(());
}

#[derive(Clone, Copy)]
enum ProtectedFileKind
{
    RuntimeLayer,
    SaveData,
}

impl ProtectedFileKind
{
    fn journal_prefix(self) -> &'static str
    {
        return match self
        {
            ProtectedFileKind::RuntimeLayer => "blocked_bootstrap",
            ProtectedFileKind::SaveData => "blocked_save",
        };
    }

    fn label(self) -> &'static str
    {
        return match self
        {
            ProtectedFileKind::RuntimeLayer => "runtime-layer",
            ProtectedFileKind::SaveData => "save",
        };
    }

    fn remedy(self) -> &'static str
    {
        return match self
        {
            ProtectedFileKind::RuntimeLayer => "install the bootstrap explicitly",
            ProtectedFileKind::SaveData => {
                "restore or back it up through the save folder, not the game root"
            }
        };
    }
}

/// Files that must never be materialized by an ordinary mod copy, whatever
/// install root they arrive through: the runtime layer (a loader DLL beside a
/// trainer ASI) and game saves (which belong in the user's save folder).
fn protected_file_kind(file: &Path, game_root: &Path) -> Option<ProtectedFileKind>
{
    if is_runtime_layer_file(file)
    {
        return Some(ProtectedFileKind::RuntimeLayer);
    }
    return if is_save_file(file, game_root) {
        Some(ProtectedFileKind::SaveData)
    } else {
        None
    };
}

/// Whether a file is a loader proxy DLL or the game executable itself: a run
/// never copies one, so previews must not count it as installable content.
pub(crate) fn is_runtime_layer_file(file: &Path) -> bool
{
    return is_protected_runtime_file(file);
}

/// Whether the adapter treats this file name as game save data, which belongs
/// in the user's save folder and is never materialized.
pub(crate) fn is_save_file(file: &Path, game_root: &Path) -> bool
{
    let Some(name) = file.file_name().and_then(OsStr::to_str) else
    {
        return false;
    };
    return discover_install_at(game_root)
        .is_some_and(|install| install.adapter.is_save_file_name(name));
}

/// Runtime-layer files must never be materialized by an ordinary mod copy,
/// whatever install root they arrive through. A folder root can include files
/// no detector classified individually (a loader DLL beside a trainer ASI), so
/// this guard is the invariant; the planner's bootstrap roots are only the
/// coarse first line of defence.
fn is_protected_runtime_file(file: &Path) -> bool
{
    let Some(name) = file.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    return crate::constants::loader_proxy_file_names()
        .iter()
        .any(|known| *known == name)
        || crate::constants::game_executable_names()
            .iter()
            .any(|known| *known == name);
}

/// Whether a profile `skip_files` pattern matches this relative source path.
/// A pattern with a slash matches the full relative path; a bare name matches
/// the file name. `*` and `?` wildcards are supported, case-insensitively.
pub(crate) fn should_skip_file(patterns: &[String], relative: &Path) -> bool
{
    let relative = relative.to_string_lossy().replace('\\', "/");
    let file_name = relative.rsplit('/').next().unwrap_or(&relative);
    return patterns.iter().any(|pattern| {
        let pattern = pattern.trim().replace('\\', "/");
        if pattern.is_empty()
        {
            return false;
        }
        if pattern.contains('/')
        {
            return wildcard_match(&pattern, &relative);
        }
        return wildcard_match(&pattern, file_name);
    });
}

/// Whether a `winners` pattern matches a game-root-relative destination. A
/// pattern with a slash matches the full relative path; a bare name matches the
/// file name. `*` and `?` wildcards are supported, case-insensitively.
pub(crate) fn winner_pattern_matches(pattern: &str, relative: &str) -> bool
{
    let pattern = pattern.trim().replace('\\', "/");
    if pattern.is_empty()
    {
        return false;
    }
    let relative = relative.replace('\\', "/");
    let file_name = relative.rsplit('/').next().unwrap_or(&relative);
    return if pattern.contains('/')
    {
        wildcard_match(&pattern, &relative)
    }
    else
    {
        wildcard_match(&pattern, file_name)
    };
}

/// Every mod id named by a `winners` pattern that matches this destination.
/// Empty means no override applies; two different ids mean nothing copies the
/// file (each pattern suppresses the other's mod).
pub(crate) fn winner_claims(winners: &BTreeMap<String, String>, relative: &str) -> Vec<String>
{
    return winners
        .iter()
        .filter(|&(pattern, _winner)| winner_pattern_matches(pattern, relative)).map(|(_pattern, winner)| winner.clone())
        .collect();
}

/// What a claimed winner the run deploys provides, as far as the run can tell
/// before copying.
#[derive(Clone, Debug)]
pub(crate) enum WinnerFiles
{
    /// Its destinations ([`winner_destination_key`]s); empty when the run
    /// copies nothing of it (disabled in its mod.json, awaiting review).
    Known(BTreeSet<String>),
    /// Its files are only known once its archive is extracted during the
    /// copy, so its claims apply as written.
    Unlisted,
}

/// Lowercased mod id → what that claimed winner provides.
pub(crate) type WinnerProvides = BTreeMap<String, WinnerFiles>;

/// Whether the currently copied mod is allowed to write `dest`: a matching
/// `winners` pattern naming another mod that provides `dest` suppresses this
/// copy. A claim by a mod that does not provide `dest` decides nothing, so the
/// file is not left without any provider.
pub(crate) fn destination_winner_allows(
    policy: &CopyPolicy<'_>,
    dest: &Path,
    game_root: &Path,
) -> bool
{
    let Some(winners) = policy.winners else {
        return true;
    };
    let relative = dest
        .strip_prefix(game_root)
        .unwrap_or(dest)
        .to_string_lossy()
        .replace('\\', "/");
    let key = winner_destination_key(dest, game_root);
    return winner_claims(winners, &relative).iter().all(|winner| {
        if winner.eq_ignore_ascii_case(policy.mod_id)
        {
            return true;
        }
        // Without the winners' files the claim stands. With them, a winner the
        // run does not deploy (disabled, awaiting review, removed from the
        // profile) provides nothing, so load order decides; one whose files
        // are only known once extracted keeps its claim as written.
        let provides = match policy.winner_provides
        {
            None => true,
            Some(provides) => match provides.get(&winner.to_lowercase())
            {
                None => false,
                Some(WinnerFiles::Known(destinations)) => destinations.contains(&key),
                Some(WinnerFiles::Unlisted) => true,
            },
        };
        return !provides;
    });
}

/// How a destination is keyed when matching winners to the files they
/// provide: relative to the game root, `/`-separated, lowercased (the game
/// folders are case-insensitive).
pub(crate) fn winner_destination_key(dest: &Path, game_root: &Path) -> String
{
    return dest
        .strip_prefix(game_root)
        .unwrap_or(dest)
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
}

fn wildcard_match(pattern: &str, text: &str) -> bool
{
    let pattern: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let text: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let (mut pattern_index, mut text_index) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut star_text = 0usize;
    while text_index < text.len()
    {
        if pattern_index < pattern.len()
            && (pattern[pattern_index] == '?' || pattern[pattern_index] == text[text_index])
        {
            pattern_index += 1;
            text_index += 1;
        }
        else if pattern_index < pattern.len() && pattern[pattern_index] == '*'
        {
            star = Some(pattern_index);
            pattern_index += 1;
            star_text = text_index;
        }
        else if let Some(star_index) = star
        {
            pattern_index = star_index + 1;
            star_text += 1;
            text_index = star_text;
        }
        else
        {
            return false;
        }
    }
    while pattern_index < pattern.len() && pattern[pattern_index] == '*'
    {
        pattern_index += 1;
    }
    return pattern_index == pattern.len();
}

/// Create and validate each distinct destination directory once. Canonicalizing
/// the game root and each parent here — rather than per file — keeps the copy
/// loop off the filesystem-heavy `canonicalize`/`create_dir_all` path while
/// preserving the same containment guarantee: no destination escapes the root.
/// Files to place from one source root into one target root.
struct DestinationPlan<'a>
{
    source_abs: &'a Path,
    target_root: &'a Path,
    files: &'a [PathBuf],
}

/// The game install and journal a copy pass writes to.
struct JournalContext<'a>
{
    game_root: &'a Path,
    journal: &'a mut dyn Write,
}

fn prepare_destination_dirs(
    plan: DestinationPlan<'_>,
    context: JournalContext<'_>,
) -> Result<(), AppError>
{
    let DestinationPlan {
        source_abs,
        target_root,
        files,
    } = plan;
    let JournalContext { game_root, journal } = context;
    let canonical_game_root = game_root.canonicalize()?;
    let mut prepared = std::collections::BTreeSet::new();
    for file in files
    {
        let rel = file.strip_prefix(source_abs).unwrap_or(file);
        let dest = target_root.join(rel);
        let Some(parent) = dest.parent() else {
            continue;
        };
        if !prepared.insert(parent.to_path_buf())
        {
            continue;
        }
        prepare_contained_parent(&dest, &canonical_game_root, journal)?;
    }
    return Ok(());
}

/// Header line declaring that the journal records every directory the copy
/// engine creates (`mkdir=`), so rollback removes exactly those and no other.
pub(crate) const DIRECTORIES_JOURNALED: &str = "dirs=journaled";

/// Create `dest`'s parent directory, refusing first when it resolves outside
/// the game root. Every journaled write (a tree copy, a single-file root, a
/// generated file) goes through this, so a junction or symlink inside the
/// game cannot carry a write out of it; rollback re-checks the same
/// containment and would otherwise refuse the journal forever.
///
/// Validation uses the nearest already-existing ancestor *before* creating
/// anything, so a rejected target leaves no stray directory behind. The
/// to-be-created segments are plain directories (never links), so resolving
/// the existing anchor is sufficient to catch an escape.
///
/// Each directory about to be created is journaled first (`mkdir=`, shallowest
/// first), so rollback removes exactly the directories the transaction made:
/// never one that existed before it, and also one whose file was then blocked,
/// skipped or found identical.
fn prepare_contained_parent(
    dest: &Path,
    canonical_game_root: &Path,
    journal: &mut dyn Write,
) -> Result<(), AppError>
{
    let Some(parent) = dest.parent() else {
        return Ok(());
    };
    let anchor = nearest_existing_ancestor(parent);
    let canonical_anchor = anchor
        .canonicalize()
        .with_context(|| format!("resolve {}", anchor.display()))?;
    if !canonical_anchor.starts_with(canonical_game_root)
    {
        return Err(AppError::Usage(format!(
            "destination escapes game root: {}",
            dest.display()
        )));
    }
    if anchor.as_path() != parent
    {
        let mut created: Vec<&Path> = parent
            .ancestors()
            .take_while(|ancestor| *ancestor != anchor.as_path())
            .collect();
        created.reverse();
        let mut records = String::new();
        for directory in created
        {
            records.push_str(&format!(
                "mkdir={}\n",
                escape_value(&directory.display().to_string())
            ));
        }
        journal
            .write_all(records.as_bytes())
            .with_context(|| format!("journal directories for {}", parent.display()))?;
    }
    fs::create_dir_all(parent)
        .with_context(|| format!("create directory {}", parent.display()))?;
    return Ok(());
}

/// The nearest ancestor of `path` (inclusive) that currently exists, walking up
/// until one is found; the filesystem root always exists, so this terminates.
fn nearest_existing_ancestor(path: &Path) -> PathBuf
{
    let mut current = path.to_path_buf();
    while !current.exists() && current.pop()
    {
    }
    return current;
}

fn worker_count(file_count: usize) -> usize
{
    if file_count <= 1
    {
        return 1;
    }
    let cpus = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1);
    return cpus.clamp(1, MAX_COPY_WORKERS).min(file_count);
}

fn copy_worker(state: CopyWorkerState<'_>, context: CopyFileContext<'_, '_>)
{
    // unbounded-loop: allow: worker stops when another worker records an error or the shared index exhausts the file list
    loop
    {
        if state
            .first_error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_some()
        {
            break;
        }
        // atomic-ordering: allow: worker index allocation needs uniqueness, not memory synchronization
        let idx = state.next.fetch_add(1, Ordering::Relaxed);
        let Some(file) = state.files.get(idx) else {
            break;
        };
        if let Err(err) = apply_copy_file(file, context)
        {
            let mut slot = state
                .first_error
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if slot.is_none()
            {
                *slot = Some(err);
            }
            break;
        }
    }
}

/// Write manager-generated `content` to `dest` as a fully journaled operation,
/// so an ephemeral run's rollback restores the prior file (or removes it when it
/// was new) exactly as it does for copied mod files. Used for `modloader.ini`,
/// whose contents the manager synthesizes rather than copies from a source tree.
///
/// The existing file is backed up (or recorded `new`) and the journal is fsynced
/// *before* the destructive write, matching [`apply_copy_file`]'s crash-safety.
pub(super) fn apply_generated_file_with_journal(
    content: &str,
    dest: &Path,
    context: &mut CopyJournalContext,
) -> Result<(), AppError>
{
    return apply_generated_bytes_with_journal(content.as_bytes(), dest, context);
}

/// Byte-exact variant for content whose encoding must be preserved (a patched
/// UTF-16 config cannot be written as a UTF-8 string).
pub(super) fn apply_generated_bytes_with_journal(
    content: &[u8],
    dest: &Path,
    context: &mut CopyJournalContext,
) -> Result<(), AppError>
{
    // An unchanged generated file (the common case on a second prepare) needs no
    // backup, journal entry or write.
    if dest.exists()
    {
        let existing = fs::read(dest)
            .with_context(|| format!("read existing generated file {}", dest.display()))?;
        if existing == content
        {
            log_debug!("kept identical generated file: {}", dest.display());
            return Ok(());
        }
    }
    let canonical_game_root = context.game_root.canonicalize()?;
    prepare_contained_parent(dest, &canonical_game_root, &mut *context.journal)?;
    let game_root = context.game_root;
    let backup_root = context.backup_root;
    let journal: SharedJournal = Mutex::new(&mut *context.journal);
    journal_destination_state(dest, game_root, backup_root, &journal)?;
    sync_shared_journal(&journal)?;
    let written_hash = write_and_hash(content, dest)?;
    // The synthetic "source" field is only journal metadata (rollback keys on the
    // destination); naming the dest keeps the line self-describing.
    write_copy_line(&journal, dest, dest, &written_hash)?;
    return Ok(());
}

/// Atomically write `content` to `dest` (temp + rename) and return its FNV hash,
/// mirroring [`copy_and_hash`] but for in-memory bytes rather than a source file.
fn write_and_hash(content: &[u8], dest: &Path) -> Result<String, AppError>
{
    let temp = temporary_sibling(dest);
    let write_result = (|| -> Result<u64, AppError> {
        let mut output =
            fs::File::create(&temp).with_context(|| format!("create {}", temp.display()))?;
        output
            .write_all(content)
            .with_context(|| format!("write {}", temp.display()))?;
        output
            .sync_all()
            .with_context(|| format!("sync {}", temp.display()))?;
        let mut hash = FNV_OFFSET;
        for &byte in content
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        Ok(hash)
    })();
    let hash = match write_result {
        Ok(hash) => hash,
        Err(err) => {
            if let Err(cleanup_err) = fs::remove_file(&temp)
            {
                log_warn!("could not remove failed temp file {}: {cleanup_err}", temp.display());
            }
            return Err(err);
        }
    };
    if let Err(err) = fs::rename(&temp, dest)
    {
        if let Err(cleanup_err) = fs::remove_file(&temp)
        {
            log_warn!("could not remove unrenamed temp file {}: {cleanup_err}", temp.display());
        }
        return Err(
            AppError::from(err).context(format!("replace {} with generated file", dest.display()))
        );
    }
    return Ok(format!("fnv64:{hash:016x}"));
}

fn apply_copy_file(file: &Path, context: CopyFileContext<'_, '_>) -> Result<(), AppError>
{
    let relative_path = install_root_relative(file, context.source_abs, RootShape::Tree);
    // The destination directory was created and validated by
    // `prepare_destination_dirs` before this loop, so the containment check and
    // directory creation are intentionally not repeated per file here.
    let dest = context.target_root.join(&relative_path);
    if let Some(kind) = protected_file_kind(file, context.game_root)
    {
        let relative = relative_path.to_string_lossy().replace('\\', "/");
        let mut journal = context
            .journal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writeln!(
            journal,
            "{}={}|{}",
            kind.journal_prefix(),
            escape_value(&relative),
            escape_value(&dest.display().to_string())
        )?;
        drop(journal);
        log_warn!(
            "blocked {} file {relative}; {}",
            kind.label(),
            kind.remedy()
        );
        return Ok(());
    }
    if let Some(policy) = context.policy
        && should_skip_file(policy.skip, &relative_path)
    {
        let relative = relative_path.to_string_lossy().replace('\\', "/");
        let mut journal = context
            .journal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writeln!(journal, "skip_file={}", escape_value(&relative))?;
        drop(journal);
        log_debug!("skipped by profile skip_files: {relative}");
        return Ok(());
    }
    if let Some(policy) = context.policy
        && !destination_winner_allows(policy, &dest, context.game_root)
    {
        let relative = dest
            .strip_prefix(context.game_root)
            .unwrap_or(&dest)
            .to_string_lossy()
            .replace('\\', "/");
        let mut journal = context
            .journal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writeln!(
            journal,
            "skip_winner={}|{}",
            escape_value(&relative),
            escape_value(policy.mod_id)
        )?;
        drop(journal);
        log_debug!("skipped {relative}: another mod is the chosen winner");
        return Ok(());
    }
    if destination_is_identical(file, &dest, context.game_root)?
    {
        log_debug!("kept identical: {}", dest.display());
        return Ok(());
    }
    journal_destination_state(
        &dest,
        context.game_root,
        context.backup_root,
        context.journal,
    )?;
    // Force the backup/new journal record to durable storage *before* the destructive
    // copy below, so a crash can never leave an overwritten game file with no
    // recoverable journal entry.
    sync_shared_journal(context.journal)?;
    // Copy source -> dest while hashing in one pass. The copied content equals
    // the source, so its hash is the source's — avoiding a re-read of dest.
    let copied_hash = copy_and_hash(file, &dest)?;
    write_copy_line(context.journal, file, &dest, &copied_hash)?;
    return Ok(());
}

/// Whether the destination already holds exactly the source bytes. Size is
/// checked first so a different-sized file never pays for two hashes. Hashes
/// come from the size+mtime cache, so an unchanged profile re-stats files
/// instead of re-reading them.
pub(crate) fn destination_is_identical(
    source: &Path,
    dest: &Path,
    game_root: &Path,
) -> Result<bool, AppError>
{
    if !dest.exists()
    {
        return Ok(false);
    }
    let source_size = fs::metadata(source)
        .with_context(|| format!("metadata {}", source.display()))?
        .len();
    let dest_size = fs::metadata(dest)
        .with_context(|| format!("metadata {}", dest.display()))?
        .len();
    if source_size != dest_size
    {
        return Ok(false);
    }
    return Ok(
        super::hash_cache::cached_content_hash(game_root, source)?
            == super::hash_cache::cached_content_hash(game_root, dest)?,
    );
}

fn journal_destination_state(
    dest: &Path,
    game_root: &Path,
    backup_root: &Path,
    journal: &SharedJournal,
) -> Result<(), AppError>
{
    if dest.exists()
    {
        let relative_backup = backup_relative_for_destination(game_root, dest)?;
        let backup = backup_root.join(relative_backup);
        // A destination can be written more than once in one transaction (two
        // install roots targeting the same file, or a settings preset layered
        // over a default). The first backup is the true original; never
        // overwrite it with an intermediate state, or rollback restores the
        // wrong bytes and its hash check fails.
        if backup.exists()
        {
            return Ok(());
        }
        if let Some(parent) = backup.parent()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("create backup directory {}", parent.display()))?;
        }
        // Back up the original through a content-addressed store: identical
        // originals are hardlinked instead of copied, so repeated runs over the
        // same large data files do not multiply backup space.
        let backup_hash = backup_original(dest, &backup, game_root)?;
        write_backup_line(journal, dest, &backup, &backup_hash)?;
    }
    else
    {
        write_new_line(journal, dest)?;
    }
    return Ok(());
}

/// Back up `dest` to `backup`, deduplicating identical originals through a
/// content-addressed store. The returned hash is the FNV hash recorded in the
/// journal.
fn backup_original(dest: &Path, backup: &Path, game_root: &Path) -> Result<String, AppError>
{
    let (fnv_hash, sha256) = file_hashes(dest)?;
    let store = crate::workspace::ContentStore::with_hex_names(
        state_directory(game_root).join("backup-store"),
    );
    // `ensure` copies atomically and verifies the stored bytes against the
    // hash, so a store entry can never be a partial or wrong-content backup.
    let object = store.ensure(dest, &sha256)?;
    match fs::hard_link(&object, backup)
    {
        Ok(()) => {}
        Err(_) => {
            // Hardlinks can fail across volumes or on an unsupported filesystem;
            // fall back to a real copy so rollback still has its backup.
            copy_file_atomic(&object, backup)?;
        }
    }
    return Ok(fnv_hash);
}

/// Stream `source` to `dest` through one reused buffer, returning the FNV hash
/// of the bytes written. A single read of `source` replaces the previous
/// copy-then-reread-to-hash, roughly halving disk reads per file.
///
/// The bytes are staged into a sibling temp file and then atomically renamed
/// over `dest`, so an observer (or a crash) never sees a half-written mix: the
/// visible destination is only ever the complete previous file or the complete
/// new one. Destinations within a copy tree are distinct, so the temp name
/// derived from `dest` cannot collide across concurrent workers.
fn copy_and_hash(source: &Path, dest: &Path) -> Result<String, AppError>
{
    let temp = temporary_sibling(dest);
    let hash = match stream_copy_to_temporary_file(source, &temp) {
        Ok(hash) => hash,
        Err(err) => {
            if let Err(cleanup_err) = fs::remove_file(&temp)
            {
                log_warn!("could not remove failed temp file {}: {cleanup_err}", temp.display());
            }
            return Err(err);
        }
    };
    // `fs::rename` replaces an existing destination on both Windows and Unix,
    // making the swap atomic. The staged bytes were fsynced before this point,
    // so the rename can never expose a renamed-but-empty destination.
    if let Err(err) = fs::rename(&temp, dest)
    {
        if let Err(cleanup_err) = fs::remove_file(&temp)
        {
            log_warn!("could not remove unrenamed temp file {}: {cleanup_err}", temp.display());
        }
        return Err(
            AppError::from(err).context(format!("replace {} with staged copy", dest.display()))
        );
    }
    return Ok(format!("fnv64:{hash:016x}"));
}

fn stream_copy_to_temporary_file(source: &Path, temp: &Path) -> Result<u64, AppError>
{
    let mut input = fs::File::open(source).with_context(|| format!("open {}", source.display()))?;
    let mut output =
        fs::File::create(temp).with_context(|| format!("create {}", temp.display()))?;
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    let mut hash = FNV_OFFSET;
    // unbounded-loop: allow: streaming stops when File::read reports EOF with a zero-byte read
    loop
    {
        let read = input
            .read(&mut buffer)
            .with_context(|| format!("read {}", source.display()))?;
        if read == 0
        {
            break;
        }
        output
            .write_all(&buffer[..read])
            .with_context(|| format!("write {}", temp.display()))?;
        for &byte in &buffer[..read]
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    // Force the staged bytes durable before the caller renames them into place.
    output
        .sync_all()
        .with_context(|| format!("sync {}", temp.display()))?;
    return Ok(hash);
}

/// A staging path alongside `dest` (same directory, hence same filesystem, so
/// the follow-up rename stays atomic).
fn temporary_sibling(dest: &Path) -> PathBuf
{
    let mut name = dest.as_os_str().to_os_string();
    name.push(".sa-tmp");
    return PathBuf::from(name);
}

fn write_backup_line(
    journal: &SharedJournal,
    dest: &Path,
    backup: &Path,
    backup_hash: &str,
) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    // One write per record: a killed process can leave a record absent, never
    // cut in half (rollback ignores an unterminated final line).
    let record = format!(
        "backup={}|{}|{}\n",
        escape_value(&dest.display().to_string()),
        escape_value(&backup.display().to_string()),
        backup_hash
    );
    guard
        .write_all(record.as_bytes())
        .with_context(|| format!("write backup journal entry for {}", dest.display()))?;
    return Ok(());
}

fn write_new_line(journal: &SharedJournal, dest: &Path) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let record = format!("new={}\n", escape_value(&dest.display().to_string()));
    guard
        .write_all(record.as_bytes())
        .with_context(|| format!("write new-file journal entry for {}", dest.display()))?;
    return Ok(());
}

fn write_copy_line(
    journal: &SharedJournal,
    file: &Path,
    dest: &Path,
    copied_hash: &str,
) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let record = format!(
        "copy={}|{}|{}\n",
        escape_value(&file.display().to_string()),
        escape_value(&dest.display().to_string()),
        copied_hash
    );
    guard
        .write_all(record.as_bytes())
        .with_context(|| format!("write copy journal entry for {}", dest.display()))?;
    return Ok(());
}
