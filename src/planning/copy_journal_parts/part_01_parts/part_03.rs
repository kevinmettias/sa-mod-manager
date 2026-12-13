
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
