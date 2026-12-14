use crate::prelude::*;
use std::io::Read;
// this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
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
    if let Some(kind) = protected_file_kind(source_abs, &dest, context.game_root)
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
        && should_skip_file(policy.skip, dest.strip_prefix(context.game_root).unwrap_or(&dest))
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
        && !has_destination_winner_allowance(policy, &dest, context.game_root)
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
    /// A destination inside the manager's own state folder.
    ManagerState,
}

impl ProtectedFileKind
{
    fn journal_prefix(self) -> &'static str
    {
        return match self
        {
            ProtectedFileKind::RuntimeLayer => "blocked_bootstrap",
            ProtectedFileKind::SaveData => "blocked_save",
            ProtectedFileKind::ManagerState => "blocked_state",
        };
    }

    fn label(self) -> &'static str
    {
        return match self
        {
            ProtectedFileKind::RuntimeLayer => "runtime-layer",
            ProtectedFileKind::SaveData => "save",
            ProtectedFileKind::ManagerState => "manager-state",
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
            ProtectedFileKind::ManagerState => {
                "the manager's own folder is never written by a mod; remove it from the package"
            }
        };
    }
}

/// Files that must never be materialized by an ordinary mod copy, whatever
/// install root they arrive through: the runtime layer (a loader DLL beside a
/// trainer ASI) and game saves (which belong in the user's save folder).
fn protected_file_kind(file: &Path, dest: &Path, game_root: &Path) -> Option<ProtectedFileKind>
{
    // A package zipped from a whole game folder carries a `.sa-mod-manager`;
    // copied to the game root it replaced the manager's profiles, and could
    // overwrite the journal the run's own cleanup needs.
    if crate::reporting::is_in_state_directory(dest, game_root)
    {
        return Some(ProtectedFileKind::ManagerState);
    }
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

/// Whether a profile `skip_files` pattern matches this relative source path.
/// A pattern with a slash matches the full relative path; a bare name matches
/// the file name. `*` and `?` wildcards are supported, case-insensitively.
/// Whether a profile `skip_files` pattern holds back a file. `path` is where a
/// run places it, relative to the game root. A bare name matches the file
/// name; one ending in `/` matches every file in that folder; a pattern with
/// folders matches the path's trailing folders and name,
/// so `data/handling.cfg` holds the file back whichever root places it there:
/// a root whose source is `data` itself, the package root, or a mod sandboxed
/// in `modloader/<mod>/data/`. (Matched against the path below the root's
/// source, the pattern missed every root that did not keep `data/` below it.)
pub(crate) fn should_skip_file(patterns: &[String], path: &Path) -> bool
{
    let path = path.to_string_lossy().replace('\\', "/");
    let path = path.trim_start_matches("./");
    let file_name = path.rsplit('/').next().unwrap_or(path);
    return patterns.iter().any(|pattern| {
        let Some(pattern) = normalized_pattern(pattern) else {
            return false;
        };
        let pattern = pattern.as_str();
        if !pattern.contains('/')
        {
            return is_wildcard_match(pattern, file_name);
        }
        // Every tail of the path that starts at a folder boundary.
        let mut start = 0;
        // unbounded-loop: allow: each pass moves past one more `/` of a finite path and stops at the last
        loop
        {
            if is_wildcard_match(pattern, &path[start..])
            {
                return true;
            }
            let Some(offset) = path[start..].find('/') else {
                return false;
            };
            start += offset + 1;
        }
    });
}

/// Whether a `winners` pattern matches a game-root-relative destination. A
/// pattern with a slash matches the full relative path; a bare name matches the
/// file name. `*` and `?` wildcards are supported, case-insensitively.
pub(crate) fn is_winner_pattern_match(pattern: &str, relative: &str) -> bool
{
    let Some(pattern) = normalized_pattern(pattern) else {
        return false;
    };
    let pattern = pattern.as_str();
    let relative = relative.replace('\\', "/");
    return if pattern.contains('/')
    {
        is_wildcard_match(pattern, &relative)
    }
    else
    {
        let file_name = relative.rsplit('/').next().unwrap_or(&relative);
        is_wildcard_match(pattern, file_name)
    };
}

/// What two skip or winner patterns share when a run matches them alike: the
/// pattern as matched, case folded as matched. Replacing or removing one by
/// its spelling instead left a twin that still matched.
pub(crate) fn pattern_identity(pattern: &str) -> Option<String>
{
    return normalized_pattern(pattern).map(|pattern| pattern.to_lowercase());
}

/// Every mod id named by a `winners` pattern that matches this destination.
/// Empty means no override applies; two different ids mean nothing copies the
/// file (each pattern suppresses the other's mod).
pub(crate) fn winner_claims(winners: &BTreeMap<String, String>, relative: &str) -> Vec<String>
{
    return winners
        .iter()
        .filter(|&(pattern, _winner)| is_winner_pattern_match(pattern, relative)).map(|(_pattern, winner)| winner.clone())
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
pub(crate) fn has_destination_winner_allowance(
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

/// A skip or winner pattern as both are matched: `/` separators and no
/// leading `./` or `/` (a pattern typed from the game folder names the same
/// path). One ending in a separator names every file in that folder; it
/// matched no file at all, so a skipped folder was still copied.
fn normalized_pattern(pattern: &str) -> Option<String>
{
    let pattern = pattern.trim().replace('\\', "/");
    let pattern = pattern.trim_start_matches("./").trim_start_matches('/');
    if pattern.is_empty()
    {
        return None;
    }
    if pattern.ends_with('/')
    {
        return Some(format!("{pattern}*"));
    }
    return Some(pattern.to_string());
}

fn is_wildcard_match(pattern: &str, text: &str) -> bool
{
    // Folded as the file system and the run fold destinations (Unicode, as
    // NTFS does): a pattern in another case names the same file.
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pattern_index, mut text_index) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut star_text = 0usize;
    while text_index < text.len()
    {
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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

/// Header record naming the game folder a journal's records were written in.
/// Every record names its file by absolute path; once the folder has moved or
/// been copied, rollback finds the same files in the folder as it is now.
pub(crate) const GAME_ROOT_RECORD: &str = "game_root=";

/// The records every transaction journal opens with.
pub(crate) fn write_journal_preamble(journal: &mut fs::File, game_root: &Path) -> Result<(), AppError>
{
    writeln!(journal, "version=1")?;
    writeln!(journal, "{DIRECTORIES_JOURNALED}")?;
    writeln!(journal, "{GAME_ROOT_RECORD}{}", escape_value(&game_root.display().to_string()))?;
    return Ok(());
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

fn apply_copy_file(file: &Path, context: CopyFileContext<'_, '_>) -> Result<(), AppError>
{
    let relative_path = install_root_relative(file, context.source_abs, RootShape::Tree);
    // The destination directory was created and validated by
    // `prepare_destination_dirs` before this loop, so the containment check and
    // directory creation are intentionally not repeated per file here.
    let dest = context.target_root.join(&relative_path);
    if let Some(kind) = protected_file_kind(file, &dest, context.game_root)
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
        && should_skip_file(policy.skip, dest.strip_prefix(context.game_root).unwrap_or(&dest))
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
        && !has_destination_winner_allowance(policy, &dest, context.game_root)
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

/// Write manager-generated `content` to `dest` as a fully journaled operation,
/// so an ephemeral run's rollback restores the prior file (or removes it when it
/// was new) exactly as it does for copied mod files. Used for `modloader.ini`
/// and patched configs, whose contents the manager synthesizes rather than
/// copies from a source tree. The bytes are written as given, so a file keeps
/// its own encoding (a UTF-16 config, a code-page `modloader.ini`).
///
/// The existing file is backed up (or recorded `new`) and the journal is fsynced
/// *before* the destructive write, matching [`apply_copy_file`]'s crash-safety.
pub(super) fn apply_generated_bytes_with_journal(
    content: &[u8],
    dest: &Path,
    context: &mut CopyJournalContext,
) -> Result<(), AppError>
{
    if crate::reporting::is_in_state_directory(dest, context.game_root)
    {
        return Err(AppError::Usage(format!(
            "refusing to write {}: it is in the manager's own state folder",
            dest.display()
        )));
    }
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
    if let Err(err) = replace_destination(&temp, dest)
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
    // The rename replaces an existing destination on both Windows and Unix,
    // making the swap atomic. The staged bytes were fsynced before this point,
    // so the rename can never expose a renamed-but-empty destination.
    if let Err(err) = replace_destination(&temp, dest)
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

/// Move a staged file over `dest`. Windows refuses to rename over a read-only
/// file, and files copied from a game disc keep that attribute: every run or
/// install that deployed over one failed with "Access is denied". The
/// destination's bytes are already backed up by then, so its attribute is
/// cleared before the rename. A scanner or indexer briefly holding the
/// destination refuses the rename too; that refusal clears, so the replace is
/// retried as every state write's is, instead of failing the whole run.
fn replace_destination(staged: &Path, dest: &Path) -> std::io::Result<()>
{
    sa_mod_manager_file_system::clear_read_only(dest)?;
    return sa_mod_manager_file_system::replace_with_staged(staged, dest);
}

/// A staging path alongside `dest` (same directory, hence same filesystem, so
/// the follow-up rename stays atomic). Rollback removes one a transaction
/// killed mid-copy left behind.
pub(crate) fn temporary_sibling(dest: &Path) -> PathBuf
{
    let mut name = dest.as_os_str().to_os_string();
    name.push(".sa-tmp");
    return PathBuf::from(name);
}

/// The fourth `backup=` field when the original file was read-only.
pub(crate) const BACKUP_READ_ONLY_MARKER: &str = "ro";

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
    // The original's read-only attribute (a config kept from being rewritten)
    // is cleared to replace it; the record keeps it so rollback restores it.
    let read_only = fs::metadata(dest).is_ok_and(|metadata| metadata.permissions().readonly());
    let read_only_field = if read_only { format!("|{BACKUP_READ_ONLY_MARKER}") } else { String::new() };
    // One write per record: a killed process can leave a record absent, never
    // cut in half (rollback ignores an unterminated final line).
    let record = format!(
        "backup={}|{}|{}{read_only_field}\n",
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
/// A SHA-256 digest is 64 hex characters.
const SHA256_HEX_BYTES: usize = 64;

use sha2::{Digest, Sha256};

/// Durably flush the shared journal (under its lock).
fn sync_shared_journal(journal: &SharedJournal) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.flush().with_context(|| "flush journal")?;
    guard.sync_all().with_context(|| "sync journal to disk")?;
    return Ok(());
}

/// Flush the journal file's buffered contents through to durable storage.
///
/// On Windows this maps to `FlushFileBuffers`; the journal is opened for
/// writing so the call is permitted.
pub(super) fn sync_journal(journal: &mut fs::File) -> Result<(), AppError>
{
    journal.flush().with_context(|| "flush journal")?;
    journal.sync_all().with_context(|| "sync journal to disk")?;
    return Ok(());
}

pub(super) fn file_hash(path: &Path) -> Result<String, AppError>
{
    return Ok(file_hashes(path)?.0);
}

/// One streaming pass yielding the journal's FNV hash and a content-addressing
/// SHA-256. The store key uses SHA-256 so a non-cryptographic FNV collision can
/// never deduplicate two different originals into one backup.
pub(super) fn file_hashes(path: &Path) -> Result<(String, String), AppError>
{
    // Stream the file through one reused fixed buffer instead of reading it all
    // into a Vec. Folding FNV chunk-by-chunk yields the same hash as folding the
    // whole file, so existing journal hashes still verify.
    let mut file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    let mut hash = FNV_OFFSET;
    let mut sha = Sha256::new();
    // unbounded-loop: allow: streaming stops when File::read reports EOF with a zero-byte read
    loop
    {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("read {}", path.display()))?;
        if read == 0
        {
            break;
        }
        sha.update(&buffer[..read]);
        for &byte in &buffer[..read]
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    let mut hex = String::with_capacity(SHA256_HEX_BYTES);
    for byte in sha.finalize()
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return Ok((format!("fnv64:{hash:016x}"), format!("sha256:{hex}")));
}

#[cfg(test)]
mod tests
{
    use super::*;


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the copy journal under judgment is what these name.
    const SAMPLE_CHUNKS: usize = 3;
    const SAMPLE_TAIL_BYTES: usize = 123;
    const SAMPLE_BYTE_MODULUS: usize = 251;
    const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;
    const SAMPLE_ENTRY_COUNT: usize = 40;
    use crate::test_support::remove_fixture_tree;


    #[test]
    fn runtime_layer_files_are_protected_at_copy_time()
    {
        assert!(is_protected_runtime_file(Path::new("bin/dinput8.dll")));
        assert!(is_protected_runtime_file(Path::new("ScriptHookV/vorbisFile.dll")));
        assert!(is_protected_runtime_file(Path::new("GTA5.exe")));
        assert!(!is_protected_runtime_file(Path::new("NativeTrainer.asi")));
        assert!(!is_protected_runtime_file(Path::new("menyooStuff/config.xml")));

        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-guard-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        assert!(matches!(
            protected_file_kind(Path::new("saves/SGTA400"), &root.join("saves").join("SGTA400"), &root),
            Some(ProtectedFileKind::SaveData)
        ));
        assert!(protected_file_kind(Path::new("plugins/thing.asi"), &root.join("plugins").join("thing.asi"), &root).is_none());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn winner_overrides_suppress_losing_mods()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let winners = BTreeMap::from([("CLEO/shared.cs".to_string(), "winner".to_string())]);
        let dest = root.join("CLEO").join("shared.cs");
        let losing = CopyPolicy {
            skip: &[],
            winners: Some(&winners),
            winner_provides: None,
            mod_id: "loser",
        };
        assert!(!has_destination_winner_allowance(&losing, &dest, &root));
        let winning = CopyPolicy {
            skip: &[],
            winners: Some(&winners),
            winner_provides: None,
            mod_id: "winner",
        };
        assert!(has_destination_winner_allowance(&winning, &dest, &root));
        let unrelated = root.join("CLEO").join("other.cs");
        assert!(has_destination_winner_allowance(&losing, &unrelated, &root));
        // When the winner's files are known, its claim decides only the files
        // it provides: one it lacks stays with the mod that has it.
        let provides = BTreeMap::from([(
            "winner".to_string(),
            WinnerFiles::Known(BTreeSet::from(["cleo/other-file.cs".to_string()])),
        )]);
        let known = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(
            has_destination_winner_allowance(&known, &dest, &root),
            "a winner that does not provide the file suppresses nothing"
        );
        let provides = BTreeMap::from([(
            "winner".to_string(),
            WinnerFiles::Known(BTreeSet::from(["cleo/shared.cs".to_string()])),
        )]);
        let known = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(!has_destination_winner_allowance(&known, &dest, &root));
        // A winner whose files are only known once extracted keeps its claim;
        // one the run does not deploy (absent) decides nothing.
        let provides = BTreeMap::from([("winner".to_string(), WinnerFiles::Unlisted)]);
        let unlisted = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(!has_destination_winner_allowance(&unlisted, &dest, &root));
        let provides = WinnerProvides::new();
        let left_out = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(has_destination_winner_allowance(&left_out, &dest, &root));
        // Claims name every matching override; reporters and preflight use them
        // to decide the effective winner without re-implementing matching.
        assert_eq!(
            winner_claims(&winners, "CLEO/shared.cs"),
            vec!["winner".to_string()]
        );
        assert!(winner_claims(&winners, "data/other.cs").is_empty());
        let with_name_only = BTreeMap::from([("shared.cs".to_string(), "winner".to_string())]);
        assert_eq!(
            winner_claims(&with_name_only, "CLEO/shared.cs"),
            vec!["winner".to_string()]
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn skip_patterns_match_names_paths_and_wildcards()
    {
        let patterns = vec![
            "script.cs".to_string(),
            "CLEO/optional/*".to_string(),
            "*.ini".to_string(),
        ];
        assert!(should_skip_file(&patterns, Path::new("CLEO/script.cs")));
        assert!(should_skip_file(&patterns, Path::new("CLEO/optional/extra.cs")));
        assert!(should_skip_file(&patterns, Path::new("data/config.ini")));
        assert!(!should_skip_file(&patterns, Path::new("data/handling.cfg")));
        assert!(!should_skip_file(&patterns, Path::new("CLEO/scripts/other.cs")));
    }

    #[test]
    fn identical_originals_share_one_backup_store_copy()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-backup-dedupe-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let original = root.join("handling.cfg");
        fs::write(&original, b"same payload").fixture("write fixture");
        let backup_a = root.join("backups").join("a").join("handling.cfg");
        let backup_b = root.join("backups").join("b").join("handling.cfg");
        fs::create_dir_all(backup_a.parent().fixture("parent")).fixture("create fixture");
        fs::create_dir_all(backup_b.parent().fixture("parent")).fixture("create fixture");

        let hash_a = backup_original(&original, &backup_a, &root).fixture("first backup");
        let hash_b = backup_original(&original, &backup_b, &root).fixture("second backup");
        assert_eq!(hash_a, hash_b);
        assert_eq!(fs::read(&backup_a).fixture("read backup"), fs::read(&backup_b).fixture("read backup"));
        let store_files = collect_files_recursive(&root.join(".sa-mod-manager").join("backup-store"))
            .fixture("store exists");
        assert_eq!(store_files.len(), 1, "one store copy for identical content");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn file_hash_streams_large_files_without_changing_the_result()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-hash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        let path = root.join("big.img");
        // Larger than HASH_BUFFER_BYTES so hashing spans several read chunks.
        let payload_bytes: Vec<u8> = (0..(HASH_BUFFER_BYTES * SAMPLE_CHUNKS + SAMPLE_TAIL_BYTES))
            .map(|index| (index % SAMPLE_BYTE_MODULUS) as u8)
            .collect();
        fs::write(&path, &payload_bytes).expect("the test fixture is created before this assertion reads it");

        assert_eq!(file_hash(&path).expect("the test fixture is created before this assertion reads it"), reference_fowler_noll_vo_hash(&payload_bytes));

        // An empty file hashes to the FNV offset basis, unchanged by streaming.
        let empty = root.join("empty.bin");
        fs::write(&empty, b"").expect("the test fixture is created before this assertion reads it");
        assert_eq!(file_hash(&empty).expect("the test fixture is created before this assertion reads it"), reference_fowler_noll_vo_hash(b""));

        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    fn reference_fowler_noll_vo_hash(bytes: &[u8]) -> String
    {
        let mut hash = FNV_OFFSET_BASIS;
        for &byte in bytes
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        return format!("fnv64:{hash:016x}");
    }

    #[test]
    fn copy_tree_copies_every_file_and_journals_it()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-copytree-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source");
        let target = game_root.join("modloader").join("dest");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        // Enough files to fan out across multiple copy workers.
        fs::create_dir_all(source.join("nested")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(journal_path.parent().expect("the test fixture is created before this assertion reads it")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&backup_root).expect("the test fixture is created before this assertion reads it");
        for idx in 0..PARALLEL_COPY_TEST_FILE_COUNT
        {
            // literal: allow test fixture value is the specimen under judgment
            let rel = if idx % PARALLEL_COPY_TEST_NESTING_MODULUS == 0 {
                // literal: allow test fixture value is the specimen under judgment
                format!("file-{idx:02}.txt")
            } else {
                format!("nested/file-{idx:02}.txt")
            };
            fs::write(source.join(rel), format!("payload-{idx}")).expect("the test fixture is created before this assertion reads it");
        }

        let mut journal = fs::File::create(&journal_path).expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &target, &mut context).expect("the test fixture is created before this assertion reads it");
        drop(journal);

        for idx in 0..PARALLEL_COPY_TEST_FILE_COUNT
        {
            // literal: allow test fixture value is the specimen under judgment
            let rel = if idx % PARALLEL_COPY_TEST_NESTING_MODULUS == 0 {
                // literal: allow test fixture value is the specimen under judgment
                format!("file-{idx:02}.txt")
            } else {
                format!("nested/file-{idx:02}.txt")
            };
            assert_eq!(
                fs::read_to_string(target.join(rel)).expect("the test fixture is created before this assertion reads it"),
                format!("payload-{idx}")
            );
        }
        let journal_text = fs::read_to_string(&journal_path).expect("the test fixture is created before this assertion reads it");
        assert_eq!(
            journal_text
                .lines()
                .filter(|l| l.starts_with("new="))
                .count(),
            SAMPLE_ENTRY_COUNT
        );
        assert_eq!(
            journal_text
                .lines()
                .filter(|l| l.starts_with("copy="))
                .count(),
            SAMPLE_ENTRY_COUNT
        );
        fs::remove_dir_all(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn prepare_destination_dirs_creates_valid_dirs_and_rejects_escapes()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-prep-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        let source = root.join("source");
        fs::create_dir_all(source.join("nested")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&game_root).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("left.txt"), "a").expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("nested/right.txt"), "b").expect("the test fixture is created before this assertion reads it");
        let files = collect_files_recursive(&source).expect("the test fixture is created before this assertion reads it");

        // A target under the game root is created and validated.
        let target = game_root.join("modloader");
        prepare_destination_dirs(
        DestinationPlan { source_abs: &source, target_root: &target, files: &files },
        JournalContext { game_root: &game_root, journal: &mut std::io::sink() },
    ).expect("the test fixture is created before this assertion reads it");
        assert!(target.join("nested").is_dir());

        // A target outside the game root is rejected before anything is created,
        // leaving no stray directory behind.
        let escaping = root.join("outside");
        let err = prepare_destination_dirs(
        DestinationPlan { source_abs: &source, target_root: &escaping, files: &files },
        JournalContext { game_root: &game_root, journal: &mut std::io::sink() },
    )
            .unwrap_err()
            .to_string();
        assert!(err.contains("escapes game root"), "{err}");
        assert!(!escaping.exists(), "rejected target must not be created");

        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[cfg(windows)]
    #[test]
    fn single_file_and_generated_writes_never_follow_a_junction_out_of_the_game()
    {
        // A tree copy refuses a destination that resolves outside the game
        // root. A single-file root (a root-level .asi) and a generated file
        // (patches, modloader.ini) must refuse it too: writing through a
        // junction puts the file outside the game, and rollback, which
        // re-checks containment, then refuses the journal forever.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-junction-escape-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        let outside = root.join("outside");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::create_dir_all(&outside).fixture("create fixture");
        let link = game_root.join("scripts");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .stdout(std::process::Stdio::null())
            .status()
            .fixture("run mklink");
        assert!(status.success(), "create the junction fixture");
        let source = root.join("source").join("spreadfix.asi");
        fs::create_dir_all(source.parent().fixture("parent")).fixture("create fixture");
        fs::write(&source, b"asi").fixture("write fixture");
        let state = game_root.join(".sa-mod-manager");
        let backup_root = state.join("backups").join("tx");
        fs::create_dir_all(&backup_root).fixture("create fixture");
        fs::create_dir_all(state.join("journals")).fixture("create fixture");
        let mut journal =
            fs::File::create(state.join("journals").join("tx.journal")).fixture("create journal");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };

        let single = apply_copy_tree_with_journal(&source, &link, &mut context)
            .expect_err("a single-file root through a junction is refused")
            .to_string();
        assert!(single.contains("escapes game root"), "{single}");
        let generated =
            apply_generated_bytes_with_journal(b"[x]\n", &link.join("generated.ini"), &mut context)
                .expect_err("a generated file through a junction is refused")
                .to_string();
        assert!(generated.contains("escapes game root"), "{generated}");
        assert_eq!(
            fs::read_dir(&outside).fixture("read outside").count(),
            0,
            "nothing is written outside the game root"
        );
        drop(journal);
        fs::remove_dir(&link).fixture("remove the junction itself");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn copies_a_single_file_install_root_into_the_target_directory()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-file-root-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("spreadfix.asi");
        let target = game_root.join("game");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        fs::create_dir_all(&target)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&backup_root)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(
            journal_path
                .parent()
                .expect("the test fixture is created before this assertion reads it"),
        )
        .expect("the test fixture is created before this assertion reads it");
        fs::write(&source, b"asi")
            .expect("the test fixture is created before this assertion reads it");

        let mut journal = fs::File::create(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &target, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        drop(journal);

        assert_eq!(
            fs::read(target.join("spreadfix.asi"))
                .expect("the test fixture is created before this assertion reads it"),
            b"asi"
        );
        let journal_text = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(journal_text.contains("new="), "{journal_text}");
        assert!(journal_text.contains("copy="), "{journal_text}");
        fs::remove_dir_all(&game_root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn repeated_copy_to_one_destination_backs_up_only_the_original()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-backup-once-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source");
        let target = game_root.join("modloader").join("dest");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        fs::create_dir_all(&source)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&target)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&backup_root)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(
            journal_path
                .parent()
                .expect("the test fixture is created before this assertion reads it"),
        )
        .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("shared.txt"), "first")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(target.join("shared.txt"), "original")
            .expect("the test fixture is created before this assertion reads it");

        let mut journal = fs::File::create(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &target, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("shared.txt"), "second")
            .expect("the test fixture is created before this assertion reads it");
        apply_copy_tree_with_journal(&source, &target, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        drop(journal);

        let journal_text = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(
            journal_text
                .lines()
                .filter(|line| line.starts_with("backup="))
                .count(),
            1
        );
        let backup = backup_root.join("modloader").join("dest").join("shared.txt");
        assert_eq!(
            fs::read_to_string(&backup)
                .expect("the test fixture is created before this assertion reads it"),
            "original"
        );
        assert_eq!(
            fs::read_to_string(target.join("shared.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "second"
        );
        fs::remove_dir_all(&game_root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn identical_destination_is_skipped_and_changed_content_is_copied()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-incremental-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source");
        let target = game_root.join("modloader").join("dest");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        fs::create_dir_all(&source)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&target)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&backup_root)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(
            journal_path
                .parent()
                .expect("the test fixture is created before this assertion reads it"),
        )
        .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("same.txt"), "same")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(target.join("same.txt"), "same")
            .expect("the test fixture is created before this assertion reads it");

        let mut journal = fs::File::create(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &target, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        let first = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(!first.contains("copy="), "identical file must not be copied");
        assert!(!first.contains("backup="), "identical file must not be backed up");

        fs::write(source.join("same.txt"), "changed")
            .expect("the test fixture is created before this assertion reads it");
        apply_copy_tree_with_journal(&source, &target, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        drop(journal);
        let second = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(second.contains("copy="), "changed file must be copied");
        assert!(second.contains("backup="), "changed file must be backed up");
        assert_eq!(
            fs::read_to_string(target.join("same.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "changed"
        );
        assert_eq!(
            fs::read_to_string(backup_root.join("modloader").join("dest").join("same.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "same"
        );

        remove_fixture_tree(&game_root);
    }

    #[test]
    fn single_file_root_is_incremental_like_a_tree()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-incremental-file-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source").join("Plugin.asi");
        let dest = game_root.join("Plugin.asi");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        fs::create_dir_all(source.parent().expect("source parent"))
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&backup_root)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(journal_path.parent().expect("journal parent"))
            .expect("the test fixture is created before this assertion reads it");
        fs::write(&source, "same")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(&dest, "same")
            .expect("the test fixture is created before this assertion reads it");

        let mut journal = fs::File::create(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &game_root, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        let first = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(!first.contains("copy="), "identical single file must not be copied: {first}");
        assert!(!first.contains("backup="), "identical single file must not be backed up: {first}");

        fs::write(&source, "changed")
            .expect("the test fixture is created before this assertion reads it");
        apply_copy_tree_with_journal(&source, &game_root, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        drop(journal);
        let second = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(second.contains("copy="), "changed single file must be copied: {second}");
        assert!(second.contains("backup="), "changed single file must be backed up: {second}");
        assert_eq!(
            fs::read_to_string(&dest)
                .expect("the test fixture is created before this assertion reads it"),
            "changed"
        );
        assert_eq!(
            fs::read_to_string(backup_root.join("Plugin.asi"))
                .expect("the test fixture is created before this assertion reads it"),
            "same"
        );
        remove_fixture_tree(&game_root);
    }

    #[test]
    fn install_root_layout_matches_folder_and_single_file_rules()
    {
        let source = Path::new("C:/mods/source");
        let file = Path::new("C:/mods/source/scripts/a.cs");
        let folder_relative = install_root_relative(file, source, RootShape::Tree);
        assert_eq!(
            folder_relative.to_string_lossy().replace('\\', "/"),
            "scripts/a.cs"
        );
        let folder_destination = install_root_destination(file, source, Path::new("C:/game"), RootShape::Tree);
        assert_eq!(
            folder_destination
                .to_string_lossy()
                .replace('\\', "/"),
            "C:/game/scripts/a.cs"
        );

        let single = Path::new("C:/mods/source/Plugin.asi");
        assert_eq!(
            install_root_relative(single, single, RootShape::SingleFile),
            PathBuf::from("Plugin.asi")
        );
        let single_destination =
            install_root_destination(single, single, Path::new("C:/game"), RootShape::SingleFile);
        assert_eq!(
            single_destination
                .to_string_lossy()
                .replace('\\', "/"),
            "C:/game/Plugin.asi"
        );
    }
    /// Fixture folders under the temporary game root: the mod's data source,
    /// the game's data folder and the transaction backup folder.
    const SAMPLE_DATA_DIRECTORIES: [&str; 3] =
        ["source/data", "data", ".sa-mod-manager/backups/tx"];
    /// The same three folders when the mod ships scripts.
    const SAMPLE_SCRIPT_DIRECTORIES: [&str; 3] =
        ["source/scripts", "scripts", ".sa-mod-manager/backups/tx"];
    /// Every folder the state-destination fixture writes into.
    const SAMPLE_WRITE_DIRECTORIES: [&str; 5] = [
        "source/scripts",
        "source/.SA-Mod-Manager/profiles",
        ".sa-mod-manager/backups/tx",
        ".sa-mod-manager/profiles",
        ".sa-mod-manager/journals",
    ];

    #[test]
    fn a_read_only_game_file_is_replaced_and_restored()
    {
        // Files copied from a game disc keep the read-only attribute, and
        // Windows refuses to rename over a read-only file: every run or
        // install that deployed over one failed with "Access is denied".
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-read-only-destination-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source").join("data");
        let target = game_root.join("data");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
        for relative in SAMPLE_DATA_DIRECTORIES
        {
            fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
        }
        fs::create_dir_all(journal_path.parent().fixture("journal parent")).fixture("create journals");
        fs::write(source.join("handling.cfg"), "modded").fixture("write the mod's file");
        let dest = target.join("handling.cfg");
        fs::write(&dest, "vanilla").fixture("write the original");
        let mut permissions = fs::metadata(&dest).fixture("stat the original").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&dest, permissions).fixture("mark the original read-only");
        fs::write(&journal_path, "version=1\n").fixture("start the journal");
        let mut journal = fs::OpenOptions::new()
            .append(true)
            .open(&journal_path)
            .fixture("open the journal");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };

        apply_copy_tree_with_journal(&source, &target, &mut context).fixture("deploy over the read-only file");
        drop(journal);

        assert_eq!(fs::read_to_string(&dest).fixture("read the deployed file"), "modded");
        crate::planning::rollback_journal(&journal_path, &game_root).fixture("roll back");
        assert_eq!(fs::read_to_string(&dest).fixture("read the restored file"), "vanilla");
        remove_fixture_tree(&game_root);
    }

    const FILE_SHARE_READ: u32 = 0x1;
    #[cfg(windows)]
    #[test]
    fn a_game_file_held_open_for_a_moment_is_still_replaced()
    {
        // An antivirus scanner or indexer opens a freshly written file without
        // delete sharing for a moment, and Windows refuses to rename over it
        // until it lets go. The run renamed once and failed whole; the state
        // writes already retried that refusal.
        use std::os::windows::fs::OpenOptionsExt;
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-held-destination-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source").join("scripts");
        let target = game_root.join("scripts");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
        for relative in SAMPLE_SCRIPT_DIRECTORIES
        {
            fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
        }
        fs::create_dir_all(journal_path.parent().fixture("journal parent")).fixture("create journals");
        fs::write(source.join("plugin.asi"), "modded").fixture("write the mod's file");
        let dest = target.join("plugin.asi");
        fs::write(&dest, "original").fixture("write the original");
        let scanner = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&dest)
            .fixture("a scanner opens the file");
        let released = std::thread::spawn(move || {
            // literal: allow: the fixture value is the specimen under judgment
            std::thread::sleep(std::time::Duration::from_millis(150)); // flakiness: allow: the sleep makes the file's modification time differ; the assertion reads that timestamp, not a fixed delay
            drop(scanner);
        });
        fs::write(&journal_path, "version=1\n").fixture("start the journal");
        let mut journal = fs::OpenOptions::new()
            .append(true)
            .open(&journal_path)
            .fixture("open the journal");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };

        let deployed = apply_copy_tree_with_journal(&source, &target, &mut context);
        drop(journal);
        released.join().fixture("the scanner lets go");

        deployed.fixture("deploy once the scanner lets go");
        assert_eq!(fs::read_to_string(&dest).fixture("read the deployed file"), "modded");
        remove_fixture_tree(&game_root);
    }

    #[test]
    fn a_mod_never_writes_into_the_managers_own_state()
    {
        // The manager keeps its profiles, journals and backups in the game
        // folder's `.sa-mod-manager`. A package zipped from a whole game folder
        // carries one, and a root copied to the game root deployed it over
        // the manager's own: the profile being run was replaced, and a
        // `journals/` copy would overwrite the journal its cleanup needs.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-state-destination-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source");
        let state = game_root.join(".sa-mod-manager");
        let backup_root = state.join("backups").join("tx");
        let journal_path = state.join("journals").join("tx.journal");
        for relative in SAMPLE_WRITE_DIRECTORIES
        {
            fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
        }
        fs::write(source.join("scripts").join("mod.asi"), "asi").fixture("the mod's file");
        fs::write(source.join(".SA-Mod-Manager").join("profiles").join("default.json"), "{}").fixture("a stray state file");
        fs::write(state.join("profiles").join("default.json"), "the user's profile").fixture("the manager's profile");
        fs::write(&journal_path, "version=1\n").fixture("start the journal");
        let mut journal = fs::OpenOptions::new()
            .append(true)
            .open(&journal_path)
            .fixture("open the journal");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };

        apply_copy_tree_with_journal(&source, &game_root, &mut context).fixture("deploy");
        drop(journal);

        assert_eq!(fs::read_to_string(game_root.join("scripts").join("mod.asi")).fixture("the mod deploys"), "asi");
        assert_eq!(
            fs::read_to_string(state.join("profiles").join("default.json")).fixture("read the manager's profile"),
            "the user's profile",
            "the manager's state is untouched"
        );
        let recorded = fs::read_to_string(&journal_path).fixture("read the journal");
        assert!(recorded.contains("blocked_state="), "the held-back file is recorded: {recorded}");
        remove_fixture_tree(&game_root);
    }


    #[test]
    fn a_winner_pattern_written_from_the_game_folder_still_matches()
    {
        // A `winners` pattern is a path relative to the game folder, and one
        // typed as such (`./data/handling.cfg`, `/data/handling.cfg`,
        // `.\\data\\handling.cfg`) is stored as typed. The matcher compared it
        // with `data/handling.cfg` literally, so the override never applied
        // and the run copied whichever mod loaded last. `skip_files` patterns
        // already drop that prefix.
        for pattern in a_winner_pattern_written_from_the_game_folder_still_matches_cases()
        {
            assert!(is_winner_pattern_match(pattern, "data/handling.cfg"), "{pattern}");
            assert!(!is_winner_pattern_match(pattern, "data/other.cfg"), "{pattern}");
        }
        assert!(is_winner_pattern_match("./*.cfg", "handling.cfg"));
    }


    /// Cases for `a_winner_pattern_written_from_the_game_folder_still_matches`, declared apart from the logic that reads them.
    fn a_winner_pattern_written_from_the_game_folder_still_matches_cases() -> Vec<&'static str>
    {
        return vec!["./data/handling.cfg", "/data/handling.cfg", ".\\data\\handling.cfg", "data/handling.cfg"];
    }
    #[test]
    fn skip_and_winner_patterns_fold_case_as_the_file_system_does()
    {
        // NTFS folds case beyond ASCII, and the run and content index fold
        // destinations the same way. Patterns were lowered ASCII-only, so a
        // skip or winner typed as `ДАННЫЕ/*` missed `данные/x.dat`: the file
        // the user skipped was copied, and the winner they named lost.
        let skip = vec!["ДАННЫЕ/*".to_string()];
        assert!(should_skip_file(&skip, Path::new("данные/x.dat")), "a skip in another case holds the file back");
        assert!(is_winner_pattern_match("МАШИНА.dff", "models/машина.dff"), "a winner in another case names the file");
        assert!(!should_skip_file(&skip, Path::new("другое/x.dat")), "another folder is not skipped");
    }
    #[test]
    fn a_pattern_ending_in_a_folder_separator_names_the_files_in_that_folder()
    {
        // `profile-skip p data/` was stored, but a pattern ending in `/`
        // matched no file, so the folder the user skipped was still copied.
        let skip = vec!["data/".to_string(), "Text\\".to_string()];
        assert!(should_skip_file(&skip, Path::new("data/handling.cfg")), "a file in the folder is skipped");
        assert!(should_skip_file(&skip, Path::new("modloader/m/data/maps/x.ipl")), "wherever a root places the folder");
        assert!(should_skip_file(&skip, Path::new("text/american.gxt")), "a backslash ends a folder too");
        assert!(!should_skip_file(&skip, Path::new("database.dat")), "a file named like the folder is not");
        assert!(is_winner_pattern_match("data/", "data/handling.cfg"), "a winner pattern names the folder's files too");
    }
    /// Fixture folders under the temporary game root: the mod's data source,
    /// the game's data folder and the transaction backup folder.
    const SAMPLE_ROLLBACK_DATA_DIRECTORIES: [&str; 3] =
        ["source/data", "data", ".sa-mod-manager/backups/tx"];

    #[test]
    fn a_read_only_game_file_is_read_only_again_after_rollback()
    {
        // A player marks a config read-only so the game cannot rewrite their
        // settings. A run cleared the attribute to replace the file, and the
        // rollback restored the bytes but not the attribute: after one run
        // and its cleanup the game could overwrite the settings again.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-read-only-restored-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source").join("data");
        let target = game_root.join("data");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
        for relative in SAMPLE_ROLLBACK_DATA_DIRECTORIES
        {
            fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
        }
        fs::create_dir_all(journal_path.parent().fixture("journal parent")).fixture("create journals");
        fs::write(source.join("gta_sa.set"), "modded").fixture("write the mod's file");
        fs::write(source.join("other.cfg"), "modded").fixture("write the mod's other file");
        let dest = target.join("gta_sa.set");
        fs::write(&dest, "vanilla").fixture("write the original");
        fs::write(target.join("other.cfg"), "vanilla").fixture("write a writable original");
        let mut permissions = fs::metadata(&dest).fixture("stat the original").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&dest, permissions).fixture("mark the original read-only");
        fs::write(&journal_path, "version=1\n").fixture("start the journal");
        let mut journal = fs::OpenOptions::new()
            .append(true)
            .open(&journal_path)
            .fixture("open the journal");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &target, &mut context).fixture("deploy over the read-only file");
        drop(journal);

        crate::planning::rollback_journal(&journal_path, &game_root).fixture("roll back");

        assert_eq!(fs::read_to_string(&dest).fixture("read the restored file"), "vanilla");
        let is_read_only = |path: &Path| fs::metadata(path).fixture("stat").permissions().readonly();
        assert!(is_read_only(&dest), "the original's read-only attribute is restored");
        assert!(!is_read_only(&target.join("other.cfg")), "a writable original stays writable");
        sa_mod_manager_file_system::clear_read_only(&dest).fixture("let the fixture go");
        remove_fixture_tree(&game_root);
    }
}
