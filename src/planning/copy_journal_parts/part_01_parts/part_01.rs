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
