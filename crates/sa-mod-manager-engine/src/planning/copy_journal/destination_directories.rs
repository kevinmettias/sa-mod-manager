//! Creating destination directories inside the game root, refusing escapes and journaling each directory made.

use super::{Path, PathBuf, Write, AppError, ErrorContext, escape_value, fs};

/// Create and validate each distinct destination directory once. Canonicalizing
/// the game root and each parent here — rather than per file — keeps the copy
/// loop off the filesystem-heavy `canonicalize`/`create_dir_all` path while
/// preserving the same containment guarantee: no destination escapes the root.
/// Files to place from one source root into one target root.
pub(super) struct DestinationPlan<'a>
{
    pub(super) source_abs: &'a Path,
    pub(super) target_root: &'a Path,
    pub(super) files: &'a [PathBuf],
}

/// The game install and journal a copy pass writes to.
pub(super) struct JournalContext<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) journal: &'a mut dyn Write,
}

pub(super) fn prepare_destination_dirs(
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
pub(super) fn prepare_contained_parent(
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
pub(super) fn nearest_existing_ancestor(path: &Path) -> PathBuf
{
    let mut current = path.to_path_buf();
    while !current.exists() && current.pop()
    {
    }
    return current;
}
