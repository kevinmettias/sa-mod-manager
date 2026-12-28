//! The patch as a list: a line with the name of the file, and one for each byte.

use super::{Changes, Write};
use std::fmt::Write as _;

pub(super) fn read(patch: &[u8]) -> Result<Changes, String>
{
    let text = std::str::from_utf8(patch).map_err(|_| return "the list of changes is no text".to_string())?;
    let mut changes = Changes::default();
    for (index, line) in text.lines().enumerate()
    {
        let line = line.trim();
        if line.is_empty() || line.starts_with('>')
        {
            continue;
        }
        let refused = || return format!("line {} is no `place:old->new`: {line}", index.saturating_add(1));
        let (at, bytes) = line.split_once(':').ok_or_else(refused)?;
        let (before, after) = bytes.split_once("->").ok_or_else(refused)?;
        let byte = |text: &str| return u8::from_str_radix(text.trim(), 16).map_err(|_| return refused());
        let at = u64::from_str_radix(at.trim(), 16).map_err(|_| return refused())?;
        let (before, after) = (byte(before)?, byte(after)?);
        match changes.writes.last_mut().filter(|last| return last.at.checked_add(u64::try_from(last.bytes.len()).unwrap_or(u64::MAX)) == Some(at))
        {
            Some(last) => {
                last.bytes.push(after);
                last.before.get_or_insert_default().push(before);
            }
            None => changes.writes.push(Write { at, before: Some(vec![before]), bytes: vec![after] }),
        }
    }
    return Ok(changes);
}

pub(super) fn write(changes: &Changes, name: &str) -> Result<Vec<u8>, String>
{
    if changes.length.is_some()
    {
        return Err("a list of changed bytes cannot make a file longer or shorter; use ips or bps".to_string());
    }
    let mut text = format!(">{name}\r\n");
    for write in &changes.writes
    {
        let mut at = write.at;
        for (before, after) in write.before.iter().flatten().zip(&write.bytes)
        {
            let _ = write!(text, "{at:08X}:{before:02X}->{after:02X}\r\n");
            at = at.saturating_add(1);
        }
    }
    return Ok(text.into_bytes());
}
