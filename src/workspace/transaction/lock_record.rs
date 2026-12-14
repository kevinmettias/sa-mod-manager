//! The lock ownership record and its on-disk text format, current and legacy.

use super::{PathBuf, Path, unix_now, BTreeMap};

#[derive(Debug)]
pub(crate) struct LockRecord
{
    pub(crate) session_id: String,
    pub(crate) game_root: Option<PathBuf>,
    /// The locked resource (a save root for save sessions).
    pub(crate) resource: Option<PathBuf>,
    pub(crate) pid: Option<u32>,
    pub(crate) created_unix: Option<u64>,
}

pub(crate) fn lock_text(
    session_id: &str,
    game_root: Option<&Path>,
    resource: Option<&Path>,
) -> String
{
    let mut text = format!(
        "session={session_id}\npid={}\ncreated={}\n",
        std::process::id(),
        unix_now()
    );
    if let Some(root) = game_root
    {
        text.push_str(&format!("game_root={}\n", root.display()));
    }
    if let Some(root) = resource
    {
        // Historical field name; save sessions lock save roots.
        text.push_str(&format!("save_root={}\n", root.display()));
    }
    return text;
}

pub(crate) fn parse_lock(text: &str) -> LockRecord
{
    let fields: BTreeMap<&str, &str> = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    if let Some(session_id) = fields.get("session")
    {
        return LockRecord {
            session_id: session_id.to_string(),
            game_root: fields.get("game_root").map(PathBuf::from),
            resource: fields.get("save_root").map(PathBuf::from),
            pid: fields.get("pid").and_then(|value| value.parse::<u32>().ok()),
            created_unix: fields
                .get("created")
                .and_then(|value| value.parse::<u64>().ok()),
        };
    }
    // Legacy formats: the main lock held only the session id; resource locks
    // held the session id and the owning game root on one line each.
    let mut lines = text.lines();
    let session_id = lines.next().map(str::trim).unwrap_or("").to_string();
    let game_root = lines
        .next()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    return LockRecord {
        session_id,
        game_root,
        resource: None,
        pid: None,
        created_unix: None,
    };
}
