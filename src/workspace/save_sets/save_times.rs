//! Save-file modification times: recording them with a manifest, keeping them
//! in a deterministic recency order, and restoring them when a revision is
//! materialized into a live folder.
//!
//! GTA IV picks the save to load at startup by the file with the newest
//! modification time. The Rockstar Launcher's cloud-save sync rewrites a
//! changed save while swapping it in place, so every save it uploads in one
//! sync can end up with the same second for a modification time; a tie then
//! resolves to the lower slot number (for example the manual `SGTA404` over
//! the newer autosave `SGTA412`). Preserving the captured per-file times and
//! spacing tied GTA IV saves by their in-game timestamps keeps the save the
//! player actually made newest.

use super::{Path, PathBuf, SaveFileManifest, BTreeMap, AppError, ErrorContext, Duration, UNIX_EPOCH, fs};

/// The order key of a GTA IV save: its in-game play timer first, then its
/// in-game date and time. Only used to break a tie between files whose
/// recorded modification times are equal (or absent).
pub(crate) type SaveRecencyKey = (u64, u64);

/// How far the newest save is placed above another save holding the same
/// recorded modification time. One second keeps the order strict even on
/// filesystems with second resolution.
pub(crate) const MTIME_STEP_NANOS: u64 = 1_000_000_000;

/// A file's modification time as nanoseconds since the Unix epoch.
pub(crate) fn file_mtime_nanos(path: &Path) -> Option<u64>
{
    let metadata = fs::metadata(path).ok()?;
    return metadata
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX));
}

/// Whether `name` is a GTA IV / EFLC save slot (`SGTA400` through `SGTA414`).
pub(crate) fn is_gta_iv_save_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let Some(digits) = lower.strip_prefix("sgta4") else
    {
        return false;
    };
    return !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit());
}

/// Read the in-game recency of a GTA IV save without interpreting the whole
/// file. Returns `None` when the file does not have the documented framing or
/// holds implausible date fields, so an edited or foreign file never decides
/// the order on its own.
pub(crate) fn gta_iv_recency_key(path: &Path, name: &str) -> Option<SaveRecencyKey>
{
    use std::io::Read;
    if !is_gta_iv_save_name(name)
    {
        return None;
    }
    let mut header = [0u8; 0x160];
    let mut file = fs::File::open(path).ok()?;
    file.read_exact(&mut header).ok()?;
    let has_bytes = |offset: usize, expected: &[u8]| {
        return header
            .get(offset..offset.saturating_add(expected.len()))
            .is_some_and(|bytes| bytes == expected);
    };
    if !has_bytes(0x0c, b"SAVE") || !has_bytes(0x110, b"BLOCK")
    {
        return None;
    }
    let word = |offset: usize| -> Option<u32> {
        return Some(u32::from_le_bytes(header.get(offset..offset.saturating_add(4))?.try_into().ok()?));
    };
    let month = word(0x141)?;
    let day = word(0x145)?;
    let hour = word(0x149)?;
    let minute = word(0x14d)?;
    let game_timer = u64::from(word(0x159)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour >= 24
        || minute >= 60
    {
        return None;
    }
    let date_ordinal = u64::from(
        month.saturating_mul(32).saturating_add(day)
            .saturating_mul(24).saturating_add(hour)
            .saturating_mul(60).saturating_add(minute),
    );
    return Some((game_timer, date_ordinal));
}

/// The modification time each file in `files` should have in the live root.
///
/// Recorded times are kept. When GTA IV save files share the newest recorded
/// time, the one that is newest by its in-game state (or by slot when the
/// header cannot be read) is moved one second later; no other file is
/// touched. Moving only the newest save keeps the folder's files at the times
/// the Rockstar Launcher last synced (with the newest save uploaded again at
/// worst, which still leaves it newest), while lowering an older save would
/// make the launcher upload that older save and date it later than the real
/// newest one.
///
/// `fallback_base` supplies the live file's own time for a legacy manifest
/// written before times were recorded, and `default_base` anchors legacy save
/// files that have neither.
pub(crate) fn effective_mtimes<F, G>(
    files: &[&SaveFileManifest],
    fallback_base: F,
    source_for: G,
    default_base: Option<u64>,
) -> BTreeMap<String, u64>
where
    F: Fn(&SaveFileManifest) -> Option<u64>,
    G: Fn(&SaveFileManifest) -> Option<PathBuf>,
{
    let mut result = BTreeMap::new();
    let mut save_files: Vec<(&SaveFileManifest, Option<u64>, Option<SaveRecencyKey>)> = Vec::new();
    for file in files
    {
        let name = file.path.rsplit('/').next().unwrap_or(&file.path);
        let base = file.mtime_unix_nanos.or_else(|| fallback_base(file));
        if is_gta_iv_save_name(name)
        {
            let key = source_for(file).and_then(|source| gta_iv_recency_key(&source, name));
            save_files.push((file, base, key));
        }
        else if let Some(base) = base
        {
            result.insert(file.path.clone(), base);
        }
    }
    let Some(latest) = save_files.iter().filter_map(|entry| entry.1).max() else
    {
        let mut untimed: Vec<&(&SaveFileManifest, Option<u64>, Option<SaveRecencyKey>)> =
            save_files.iter().collect();
        untimed.sort_by(|left, right| {
            return right
                .2
                .cmp(&left.2)
                .then_with(|| right.0.path.cmp(&left.0.path));
        });
        let Some(base) = default_base else
        {
            return result;
        };
        for (position, entry) in untimed.into_iter().enumerate()
        {
            let offset = u64::try_from(position).unwrap_or(u64::MAX).saturating_mul(MTIME_STEP_NANOS);
            result.insert(entry.0.path.clone(), base.saturating_sub(offset));
        }
        return result;
    };
    for entry in &save_files
    {
        if let Some(base) = entry.1
        {
            result.insert(entry.0.path.clone(), base);
        }
    }
    let mut tied: Vec<&(&SaveFileManifest, Option<u64>, Option<SaveRecencyKey>)> =
        save_files.iter().filter(|entry| entry.1 == Some(latest)).collect();
    if tied.len() > 1
    {
        tied.sort_by(|left, right| {
            return right
                .2
                .cmp(&left.2)
                .then_with(|| right.0.path.cmp(&left.0.path));
        });
        if let Some(winner) = tied.first()
        {
            if let Some(updated) = result.get_mut(&winner.0.path)
            {
                *updated = latest.saturating_add(MTIME_STEP_NANOS);
            }
        }
    }
    let mut untimed: Vec<&(&SaveFileManifest, Option<u64>, Option<SaveRecencyKey>)> =
        save_files.iter().filter(|entry| entry.1.is_none()).collect();
    untimed.sort_by(|left, right| {
        return right
            .2
            .cmp(&left.2)
            .then_with(|| right.0.path.cmp(&left.0.path));
    });
    let mut previous = latest;
    for entry in untimed
    {
        let effective = match default_base
        {
            Some(base) if base < previous => base,
            _ => previous.saturating_sub(MTIME_STEP_NANOS),
        };
        previous = effective;
        result.insert(entry.0.path.clone(), effective);
    }
    return result;
}

/// Give the files a manifest names the modification times the manifest
/// records. Used after a session's capture to put the ordered times back on
/// live saves the Rockstar Launcher's cloud sync rewrote in place.
pub(crate) fn apply_manifest_timestamps(root: &Path, manifest: &super::SaveRootManifest) -> Result<(), AppError>
{
    for file in &manifest.files
    {
        let Some(nanos) = file.mtime_unix_nanos else
        {
            continue;
        };
        if super::is_unowned_save_path(&file.path)
        {
            continue;
        }
        let path = root.join(&file.path);
        if path.is_file()
        {
            set_file_mtime_nanos(&path, nanos)?;
        }
    }
    return Ok(());
}

/// A minimal GTA IV PC save with the documented header and block framing,
/// carrying the block 0 simple-vars fields the recency key reads. Tests use it
/// to make two saves differ in content and in-game time.
#[cfg(test)]
pub(crate) fn sample_gta_iv_save_bytes(game_timer: u32, month: u32, day: u32, hour: u32, minute: u32) -> Vec<u8>
{
    let mut bytes = vec![0u8; 0x110];
    if let Some(version) = bytes.get_mut(0..4)
    {
        version.copy_from_slice(&57u32.to_le_bytes());
    }
    if let Some(tag) = bytes.get_mut(0x0c..0x10)
    {
        tag.copy_from_slice(b"SAVE");
    }
    let mission: Vec<u16> = "Do You Have Protection?".encode_utf16().collect();
    for (index, unit) in mission.iter().enumerate()
    {
        let start = index.saturating_mul(2).saturating_add(0x10);
        if let Some(slot) = bytes.get_mut(start..start.saturating_add(2))
        {
            slot.copy_from_slice(&unit.to_le_bytes());
        }
    }
    bytes.extend_from_slice(b"BLOCK");
    bytes.extend_from_slice(&0xb9u32.to_le_bytes());
    let mut payload = vec![0u8; 0xb0];
    // Field offsets are relative to the block size dword (`anchor`); the
    // payload starts 4 bytes after it.
    let put = |payload: &mut [u8], anchor_plus: usize, value: u32| {
        let offset = anchor_plus.saturating_sub(4);
        if let Some(slot) = payload.get_mut(offset..offset.saturating_add(4))
        {
            slot.copy_from_slice(&value.to_le_bytes());
        }
    };
    put(&mut payload, 0x2c, month);
    put(&mut payload, 0x30, day);
    put(&mut payload, 0x34, hour);
    put(&mut payload, 0x38, minute);
    put(&mut payload, 0x44, game_timer);
    bytes.extend_from_slice(&payload);
    for _ in 1..32
    {
        bytes.extend_from_slice(b"BLOCK");
        bytes.extend_from_slice(&9u32.to_le_bytes());
    }
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(b"END\0");
    return bytes;
}

/// Put a file's modification time at `nanos` (Unix epoch nanoseconds), leaving
/// it untouched when it already holds exactly that time. A read-only save is
/// made writable for the timestamp update, as restoring its bytes does.
pub(crate) fn set_file_mtime_nanos(path: &Path, nanos: u64) -> Result<(), AppError>
{
    if file_mtime_nanos(path) == Some(nanos)
    {
        return Ok(());
    }
    let target = UNIX_EPOCH
        .checked_add(Duration::from_nanos(nanos))
        .ok_or_else(|| AppError::Tool(format!("invalid modification time {nanos} for {}", path.display())))?;
    let apply = || -> std::io::Result<()> {
        return fs::File::options()
            .write(true)
            .open(path)?
            .set_modified(target);
    };
    if apply().is_err()
    {
        sa_mod_manager_file_system::clear_read_only(path)
            .with_context(|| format!("make {} writable", path.display()))?;
        apply().with_context(|| format!("set the modification time of {}", path.display()))?;
    }
    return Ok(());
}
