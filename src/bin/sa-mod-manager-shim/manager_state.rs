//! What the manager recorded in the game folder: the active profile, its title, and runs still applied.

use std::ffi::OsStr;
use std::path::Path;

/// Whether a native run is still applied to the game folder. Journals of
/// finished runs and of permanent installs stay until gc, so their mere
/// presence says nothing; the manager's deploy history records each run as
/// `prepared` and, when cleaned up, `rolled-back`. A run whose last event is
/// `prepared` and whose journal still exists is still applied.
pub(super) fn has_pending_journal(root: &Path) -> bool
{
    let history = root.join(".sa-mod-manager").join("deploy-history.jsonl");
    let Ok(text) = std::fs::read_to_string(history) else {
        return false;
    };
    let mut last_kind: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for line in text.lines()
    {
        let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let (Some(kind), Some(journal)) = (
            event.get("kind").and_then(serde_json::Value::as_str),
            event.get("journal").and_then(serde_json::Value::as_str),
        ) else {
            continue;
        };
        // Paired by transaction id, the journal's file name, as the
        // manager pairs them: a cleanup records the journal as it was
        // given (relative to the game folder, another spelling), which
        // the run's absolute path does not match.
        let name = journal.rsplit(['/', '\\']).next().unwrap_or(journal);
        let transaction = name.strip_suffix(".journal").unwrap_or(name);
        last_kind.insert(transaction.to_ascii_lowercase(), kind.to_string());
    }
    let journals = root.join(".sa-mod-manager").join("journals");
    return last_kind.iter().any(|(transaction, kind)| {
        let journal = journals.join(format!("{transaction}.journal"));
        return kind == "prepared" && journal.is_file();
    });
}

pub(super) fn read_active_profile(root: &Path) -> Option<String>
{
    let path = root.join(".sa-mod-manager").join("active-profile");
    let text = std::fs::read_to_string(path).ok()?;
    let name = text.trim();
    if name.is_empty()
    {
        return None;
    }
    return Some(name.to_string());
}

/// The active profile's owner-facing title, or its id when it has none.
///
/// The dialog and the manager UI show the same name; the id stays the
/// stable key on disk and in `active-profile`.
pub(super) fn profile_display_name(root: &Path, profile: &str) -> String
{
    let Some(file) = Path::new(profile).file_name().and_then(OsStr::to_str)
    else
    {
        return profile.to_string();
    };
    let path = root
        .join(".sa-mod-manager")
        .join("profiles")
        .join(format!("{file}.json"));
    let Some(text) = std::fs::read_to_string(path).ok()
    else
    {
        return profile.to_string();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
    else
    {
        return profile.to_string();
    };
    return value
        .get("display_name")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| profile.to_string());
}
