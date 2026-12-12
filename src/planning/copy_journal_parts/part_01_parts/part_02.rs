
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
