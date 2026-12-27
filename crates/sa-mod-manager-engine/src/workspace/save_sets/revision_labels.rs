//! A revision's manual label and tags, kept in the index and the revision's own copy.

use super::{SaveRevisionTarget, SaveSetRevision, AppError, read_save_set_index, SetLock, write_save_set_index, revision_directory, write_text_atomic};

/// A revision's manual label and tags; `clear` removes both.
pub struct RevisionLabel<'a>
{
    pub label: Option<&'a str>,
    pub tags: &'a [String],
    pub clear: bool,
}

pub fn label_save_revision(
    target: &SaveRevisionTarget<'_>,
    changes: &RevisionLabel<'_>,
) -> Result<SaveSetRevision, AppError>
{
    let SaveRevisionTarget {
        game_root,
        set,
        revision_id,
    } = *target;
    let RevisionLabel { label, tags, clear } = *changes;
    let _changing = SetLock::wait_for(game_root, set)?;
    let mut index = read_save_set_index(game_root, set)?;
    let Some(revision) = index
        .revisions
        .iter_mut()
        .find(|revision| revision.id == revision_id)
    else
    {
        return Err(AppError::Usage(format!(
            "save set `{set}` has no revision `{revision_id}`"
        )));
    };
    if clear
    {
        revision.label = None;
        revision.tags.clear();
    }
    else
    {
        if let Some(label) = label.map(str::trim).filter(|label| !label.is_empty())
        {
            revision.label = Some(label.to_string());
        }
        for tag in tags.iter().map(|tag| tag.trim()).filter(|tag| !tag.is_empty())
        {
            if !revision.tags.iter().any(|existing| existing == tag)
            {
                revision.tags.push(tag.to_string());
            }
        }
    }
    let updated = revision.clone();
    write_save_set_index(game_root, &index)?;
    // Keep the per-revision copy in sync; the index remains the authority.
    let revision_path = revision_directory(game_root, set, revision_id).join("revision.json");
    if revision_path.is_file()
    {
        let text = serde_json::to_string_pretty(&updated)
            .map_err(|err| AppError::Tool(format!("serialize revision: {err}")))?;
        write_text_atomic(&revision_path, &format!("{text}\n"))?;
    }
    return Ok(updated);
}
