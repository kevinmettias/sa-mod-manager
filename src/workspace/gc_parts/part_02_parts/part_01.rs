/// Find `*.staging-*` debris files under the manager state, outside the
/// `skip` folders. Directory entries are walked without following links, so a
/// junction cannot pull the sweep out of the state tree.
/// Record the revisions named by a journal file's `journal=` lines.
fn protect_journal_entries(text: &str, protected: &mut BTreeSet<String>)
{
    for line in text.lines()
    {
        let Some(value) = line.strip_prefix("journal=") else {
            continue;
        };
        let Some(stem) = Path::new(value).file_stem().and_then(OsStr::to_str) else {
            continue;
        };
        protected.insert(stem.to_string());
    }
}

fn remove_path(path: &Path) -> Result<(), AppError>
{
    if path.is_dir()
    {
        return fs::remove_dir_all(path)
            .with_context(|| format!("remove {}", path.display()));
    }
    return fs::remove_file(path).with_context(|| format!("remove {}", path.display()));
}

/// The disk a backup set takes, counting each file's size shared out across
/// its hard links. Identical originals are hardlinked through the backup
/// store, so two runs' backups of one file take its size once: counting
/// every link at full size made the size cap remove backups to free space
/// they share with others and never free. The shares of all of a file's
/// links add up to its size, so the backups' total stays the real total.
fn backup_storage_share(path: &Path) -> u64
{
    return collect_files_recursive(path)
        .map(|files| {
            files
                .iter()
                .filter_map(|file| {
                    let size = fs::metadata(file).ok()?.len();
                    let links = super::cow::link_count(file).unwrap_or(1).max(1);
                    return Some(size / links);
                })
                .sum()
        })
        .unwrap_or(0);
}

/// Entries of the manager's tmp/ older than the transient window. Every one is
/// scratch its command removes when it finishes; one still there afterwards
/// was left by a process that was killed. Their names carry the owning
/// process id (`unpacked-<pid>-<n>`, `vfs-launch-<pid>-<time>`), and one whose
/// process still runs is in use (a long VFS session mounts its staging).
fn collect_stale_scratch(directory: &Path, age: Duration, report: &mut GcReport)
{
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let owner = name
            .split(['-', '.'])
            .find_map(|token| token.parse::<u32>().ok());
        if owner.is_some_and(super::transaction::process_is_alive) || !is_older_than(&path, age)
        {
            continue;
        }
        report.freed_bytes += path_size(&path);
        report.staging.push(path);
    }
}

fn collect_stale_staging_files(
    directory: &Path,
    skip: &[PathBuf],
    age: Duration,
    report: &mut GcReport,
)
{
    let Ok(entries) = fs::read_dir(directory)
    else
    {
        return;
    };
    for entry in entries.flatten()
    {
        let Ok(file_type) = entry.file_type()
        else
        {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir()
        {
            if !skip.contains(&path)
            {
                collect_stale_staging_files(&path, skip, age, report);
            }
            continue;
        }
        if !file_type.is_file()
        {
            continue;
        }
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if entry.file_name().to_string_lossy().contains(".staging-")
            && is_older_than(&path, age)
        {
            report.freed_bytes += path_size(&path);
            report.staging.push(path);
        }
    }
}

fn is_older_than(path: &Path, age: Duration) -> bool
{
    let Ok(modified) = fs::metadata(path).and_then(|metadata| metadata.modified()) else {
        return false;
    };
    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return false;
    };
    return elapsed >= age;
}

fn path_size(path: &Path) -> u64
{
    return if path.is_file() {
        fs::metadata(path).map(|metadata| metadata.len()).unwrap_or(0)
    } else {
        collect_files_recursive(path)
            .map(|files| {
                files
                    .iter()
                    .filter_map(|file| fs::metadata(file).ok())
                    .map(|metadata| metadata.len())
                    .sum()
            })
            .unwrap_or(0)
    };
}
