//! The open save once it was written again, by its game most of the time: the
//! editor goes on with the save as it is now, and what is staged goes along.

use super::super::super::window::{ManagerWindow, ReviewRow, SaveEditorLoaded, edited_rows};
use super::save_bar::changes;
use super::staging::listed_address;
use super::value_check::value_problem;

impl ManagerWindow
{
    /// Read the open save again when it is another than the one that was read. A
    /// closed editor reads its save when it is opened, unless changes are staged.
    pub(crate) fn editor_follows_its_save(&mut self)
    {
        let editor = &mut self.save_editor;
        let is_wanted = editor.open || !editor.edits.is_empty();
        let Some(loaded) = editor.loaded.as_ref().filter(|_| return is_wanted) else
        {
            return;
        };
        // A file that is away for the moment says nothing yet.
        let Ok(now) = loaded.place.read() else
        {
            return;
        };
        if loaded.bytes().is_none_or(|read| return read == now)
        {
            return;
        }
        let staged: Vec<(String, String)> =
            editor.edits.iter().map(|(address, value)| return (address.to_string(), value.to_string())).collect();
        let before = edited_rows(loaded, &staged);
        let (place, shown) = (loaded.place.clone(), loaded.path.clone());
        let (waiting, block, sought) = (editor.waiting.take(), editor.block_filter, editor.raw_search.clone());
        let is_read = self.save_editor_load(place, shown);
        let editor = &mut self.save_editor;
        editor.waiting = waiting;
        if !is_read
        {
            let reason = editor.error.take().unwrap_or_default();
            editor.error = Some(format!("This save was written again, and what is there now cannot be read: {reason}"));
            return;
        }
        editor.block_filter = block;
        editor.raw_search = sought;
        let Some(loaded) = editor.loaded.as_mut() else
        {
            return;
        };
        if staged.is_empty()
        {
            editor.message = Some("This save was written again. The editor shows it as it is now".to_string());
            return;
        }
        let Carried { edits, notes } = carry_over(loaded, staged, &before);
        let count = loaded.count(edits.iter().map(|(address, _)| return address.as_str()));
        // They were staged before, so nobody is asked about them again.
        let was_protected = editor.edits.is_protected();
        editor.edits.protect(false);
        editor.edits.change_all("your changes", edits.into_iter().map(|(address, value)| return (address, Some(value))));
        editor.edits.protect(was_protected);
        let summary = if count == 0
        {
            "This save was written again, and none of your changes is left to make".to_string()
        }
        else
        {
            format!("This save was written again. You still have {} staged, now for the save as it is", changes(count))
        };
        editor.message = Some(summary.clone());
        editor.tell_of_write(summary, notes);
    }
}

/// What is staged for the save as it is now, and what the user should know of it.
struct Carried
{
    edits: Vec<(String, String)>,
    notes: Vec<String>,
}

/// Fit what was `staged` for the save before into the one that is `loaded` now.
/// `before` says what those edits were to replace.
fn carry_over(loaded: &mut SaveEditorLoaded, staged: Vec<(String, String)>, before: &[ReviewRow]) -> Carried
{
    let mut edits = Vec::new();
    let mut refused = Vec::new();
    for (address, value) in staged
    {
        let fitted = listed_address(loaded, &address)
            .and_then(|address| return value_problem(loaded, &address, &value).map_or(Ok(address), Err));
        match fitted
        {
            Ok(address) =>
            {
                let is_there = loaded.row(&address).is_some_and(|row| return row.value == value);
                if !is_there
                {
                    edits.push((address, value));
                }
            }
            Err(reason) => refused.push(format!("{} is not staged any more: {reason}", loaded.called(&address))),
        }
    }
    let now = edited_rows(loaded, &edits);
    let moved = now.iter().filter_map(|row| {
        let was = before.iter().find(|was| return was.name == row.name && was.group == row.group)?;
        return (was.old != row.old)
            .then(|| return format!("{} was {} and is {} now; your change makes it {}", row.name, was.old, row.old, row.new));
    });
    let notes = refused.into_iter().chain(moved).collect();
    return Carried { edits, notes };
}

#[cfg(test)]
mod tests
{
    use super::super::super::super::window::{ManagerWindow, ReviewFrom};
    use super::super::named_values::held;
    use super::super::tests::{editor_on_sample, fixture_root};
    use std::path::Path;

    fn money(ui: &ManagerWindow) -> Option<String>
    {
        return ui.save_editor.loaded.as_ref().and_then(|loaded| return held(loaded, "player_info.money")).map(str::to_string);
    }

    /// The sample save with this much money in it.
    fn sample_with_money(root: &Path, money: &str) -> Vec<u8>
    {
        let folder = root.join("played-on");
        std::fs::create_dir_all(&folder).expect("create folder");
        let (mut ui, save) = editor_on_sample(&folder);
        ui.save_editor_stage_address("player_info.money", money);
        ui.save_editor_apply(None);
        return std::fs::read(save).expect("read the save");
    }

    #[test]
    fn the_editor_goes_on_with_a_save_that_was_written_again()
    {
        let root = fixture_root("editor-newer-save");
        let played_on = sample_with_money(&root, "500");
        let (mut ui, save) = editor_on_sample(&root);
        std::fs::write(&save, &played_on).expect("the game saves");
        ui.saves_changed_on_disk();
        assert_eq!(money(&ui).as_deref(), Some("500"), "{:?}", ui.save_editor.error);

        std::fs::remove_file(&save).expect("the save goes");
        ui.saves_changed_on_disk();
        assert_eq!(money(&ui).as_deref(), Some("500"), "what was read stays while there is nothing else");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn staged_changes_go_along_to_the_newer_save_and_can_be_applied()
    {
        // The user was told to open the save again and to repeat the changes.
        let root = fixture_root("editor-newer-save-staged");
        let played_on = sample_with_money(&root, "500");
        let (mut ui, save) = editor_on_sample(&root);
        ui.save_editor_stage_address("player_info.money", "7");
        let staged = ui.save_editor.edits.len();
        ui.review_staged(ReviewFrom::Editor, None);
        std::fs::write(&save, &played_on).expect("the game saves");
        ui.saves_changed_on_disk();

        assert_eq!(ui.save_editor.edits.len(), staged);
        let review = ui.apply_review.as_ref().expect("the review stays open");
        let shown: Vec<_> = review.rows.iter().map(|row| return (row.old.as_str(), row.new.as_str())).collect();
        assert_eq!(shown, [("$500", "$7")]);
        assert!(review.refusal.is_none(), "{:?}", review.refusal);
        let notes = ui.save_editor.write_report.as_ref().map(|report| return report.notes.join("\n")).unwrap_or_default();
        assert!(notes.contains("is $500 now; your change makes it $7"), "{notes}");

        ui.save_editor_apply(None);
        assert_eq!(money(&ui).as_deref(), Some("7"), "{:?}", ui.save_editor.error);
        assert!(ui.save_editor.edits.is_empty());
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_change_the_newer_save_has_already_is_not_staged_any_more()
    {
        let root = fixture_root("editor-newer-save-same");
        let played_on = sample_with_money(&root, "500");
        let (mut ui, save) = editor_on_sample(&root);
        ui.save_editor_stage_address("player_info.money", "500");
        ui.save_editor.open = false;
        std::fs::write(&save, &played_on).expect("the game saves");
        ui.saves_changed_on_disk();
        assert!(ui.save_editor.edits.is_empty());
        assert_eq!(money(&ui).as_deref(), Some("500"));
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
