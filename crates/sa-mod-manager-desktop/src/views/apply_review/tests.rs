//! The review of a made-up save of Saints Row 2, in which the first missions of
//! each gang are done: the second one is next, the third one comes too early.

use crate::window::{ManagerWindow, ReviewFrom, SaveLabel, Wish};
use super::super::shown_words::{press, shown_words};
use std::path::{Path, PathBuf};

const NEXT: (&str, &str) = ("rn02", "Laundry Day");
const TOO_EARLY: (&str, &str) = ("rn03", "Road Rage");
const APPLY: &str = "Apply to save";
const AGREE: &str = "I know, and want it written";

struct Reviewed
{
    root: PathBuf,
    save: PathBuf,
    ui: ManagerWindow,
    before: Vec<u8>,
}

impl Reviewed
{
    /// A window in which some missions are marked done, with the review open.
    fn with(name: &str, missions: &[(&str, &str)]) -> Self
    {
        return Self::of(name, "missions", missions);
    }

    /// The same with items of any category.
    fn of(name: &str, category: &str, items: &[(&str, &str)]) -> Self
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-review-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("create the fixture");
        std::fs::write(root.join("SR2_pc.exe"), b"game").expect("write the program of the game");
        let save = root.join("played.bbsave");
        let fixture = crate::test_support::repository_root().join("packages/saints-row-2/fixtures/progress_fixture.bbsave");
        std::fs::copy(fixture, &save).expect("copy a save");
        let before = std::fs::read(&save).expect("read the save");
        let mut ui = ManagerWindow::new(root.clone(), crate::preferences::UiPreferences::default());
        ui.save_source.pick(save.clone());
        let label = SaveLabel { place: save.clone().into(), path: save.clone(), origin: String::new(), is_picked: true, doubt: None };
        for (item, _) in items
        {
            ui.completion.save_marks.want(&label, category, item, Wish { done: true, is_done: false });
        }
        ui.review_staged(ReviewFrom::Marks, None);
        assert!(ui.apply_review.is_some(), "{:?}", ui.last_error);
        return Self { root, save, ui, before };
    }

    fn words(&mut self) -> String
    {
        return shown_words(|context| self.ui.apply_review_dialog(context));
    }

    fn press(&mut self, words: &str)
    {
        press(|context| self.ui.apply_review_dialog(context), words);
    }

    fn is_untouched(&self) -> bool
    {
        return read(&self.save) == self.before;
    }
}

#[test]
fn a_note_that_all_changes_of_a_group_share_is_said_once()
{
    let (first, second) = (("SX_rag_own", "On the Rag"), ("SX_plas_own", "Image as Designed"));
    let another_hood = ("SU_rim_own", "Rim Jobs");
    let notes = |name: &str, stores: &[(&str, &str)]| {
        let mut reviewed = Reviewed::of(name, "stores", stores);
        let words = reviewed.words();
        assert!(stores.iter().all(|(_, store)| return words.contains(store)), "{words}");
        return words.matches("The game offers it only after").count();
    };
    assert_eq!(notes("note-shared", &[first, second]), 1);
    assert_eq!(notes("note-alone", &[first]), 1);
    assert_eq!(notes("notes-differ", &[first, second, another_hood]), 3);
}

impl Drop for Reviewed
{
    fn drop(&mut self)
    {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn read(path: &Path) -> Vec<u8>
{
    return std::fs::read(path).expect("read the save");
}

#[test]
fn every_change_is_listed_with_the_file_and_the_backup_and_the_button_writes_it()
{
    let mut review = Reviewed::with("offered", &[NEXT]);
    let words = review.words();
    for told in [NEXT.1, "done", "not done", "It must be closed, and it is", "Writes 1 change."]
    {
        assert!(words.contains(told), "{told:?} in {words}");
    }
    assert!(words.contains("played.bbsave") && words.contains("A copy of the save as it is now goes to"), "{words}");
    assert!(!words.contains("Risky"), "{words}");
    assert!(review.is_untouched(), "looking writes nothing");

    review.press(APPLY);
    assert!(!review.is_untouched());
    assert!(review.ui.apply_review.is_none(), "it closes");
    assert_eq!(review.ui.completion.save_marks.count(), 0);
    assert!(review.ui.completion.save_marks.written.is_some(), "it can be put back");
    review.ui.take_back_save_marks();
    assert!(review.is_untouched(), "{:?}", review.ui.last_error);
}

#[test]
fn a_risky_change_is_written_only_after_it_is_ticked()
{
    let mut review = Reviewed::with("risky", &[TOO_EARLY]);
    let words = review.words();
    assert!(words.contains("Risky: The game offers it only after") && words.contains(NEXT.1), "{words}");
    assert!(words.contains("Tick the risky change first"), "{words}");
    review.press(APPLY);
    assert!(review.is_untouched(), "the button is off");
    assert!(review.ui.apply_review.is_some());

    review.press(AGREE);
    assert!(!review.words().contains("Tick the risky change first"));
    assert!(review.is_untouched(), "a tick writes nothing");
    review.press(APPLY);
    assert!(!review.is_untouched());
}

#[test]
fn many_risky_changes_have_one_tick_that_says_so()
{
    let mut review = Reviewed::with("many", &[TOO_EARLY, ("bh03", "Waste Not Want Not")]);
    let all = "I know that all 2 risky changes above can break something, and want them written";
    assert!(review.words().contains("Tick the 2 risky changes first"));
    review.press(all);
    assert_eq!(review.ui.apply_review.as_ref().map(|review| return review.open_risks()), Some(0));
    review.press(all);
    assert_eq!(review.ui.apply_review.as_ref().map(|review| return review.open_risks()), Some(2));
}

#[test]
fn a_change_that_is_left_out_changes_what_is_said_of_the_others()
{
    let mut review = Reviewed::with("left-out", &[NEXT, TOO_EARLY]);
    assert!(!review.words().contains("Risky"), "together they are a chain");
    let next = review.ui.apply_review.as_ref().and_then(|review| return review.rows.iter().find(|row| return row.name == NEXT.1).cloned());
    review.ui.leave_out(&next.expect("the change is listed"));
    assert_eq!(review.ui.completion.save_marks.count(), 1);
    let words = review.words();
    assert!(words.contains("Risky") && words.contains(TOO_EARLY.1), "{words}");
    let last = review.ui.apply_review.as_ref().and_then(|review| return review.rows.first().cloned());
    review.ui.leave_out(&last.expect("one is left"));
    assert!(review.ui.apply_review.is_none(), "nothing is left to write");
    assert!(review.is_untouched());
}

#[test]
fn going_on_keeps_everything_staged()
{
    let mut review = Reviewed::with("go-on", &[NEXT]);
    review.press("Go on changing");
    assert!(review.ui.apply_review.is_none());
    assert_eq!(review.ui.completion.save_marks.count(), 1);
    assert!(review.is_untouched());
}

#[test]
fn a_save_that_changed_meanwhile_is_not_written_over()
{
    let mut review = Reviewed::with("changed", &[NEXT]);
    let other: Vec<u8> = review.before.iter().rev().copied().collect();
    std::fs::write(&review.save, &other).expect("the game saves");
    review.press(APPLY);
    assert_eq!(read(&review.save), other);
    let words = review.words();
    assert!(review.ui.apply_review.is_some() && words.contains("changed"), "{words}");
}
