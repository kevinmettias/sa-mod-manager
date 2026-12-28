//! Checklist items the user wants done or not done in the save, collected until
//! they are written there together.

use super::BTreeMap;
use super::save_source::{SaveLabel, SavePlace};
use crate::capabilities::progress::{ItemMark, ProgressLayout, ProgressReport};
use crate::workspace::save_editing::taking_back::WrittenEdit;

/// The marks for one save. The checklist and the map share them.
#[derive(Default)]
pub(crate) struct SaveMarks
{
    save: Option<SaveLabel>,
    wanted: BTreeMap<(String, String), bool>,
    /// The ones that were written last, until another save is shown.
    pub(crate) written: Option<WrittenMarks>,
}

/// Marks that are in the save now, and the way back from them.
#[derive(Clone)]
pub(crate) struct WrittenMarks
{
    /// The save as it is with them.
    pub(crate) place: SavePlace,
    pub(crate) name: String,
    pub(crate) count: usize,
    pub(crate) edit: WrittenEdit,
}

impl SaveMarks
{
    /// Ask for an item to be `done` in `save`; asking for what the save says
    /// already takes the wish back.
    pub(crate) fn want(&mut self, save: &SaveLabel, category: &str, item: &str, wish: Wish)
    {
        if !self.save.as_ref().is_some_and(|known| return is_same_save(&known.place, &save.place))
        {
            self.wanted.clear();
        }
        self.save = Some(save.clone());
        let key = (category.to_string(), item.to_string());
        if wish.done == wish.is_done
        {
            self.wanted.remove(&key);
        }
        else
        {
            self.wanted.insert(key, wish.done);
        }
    }

    /// What the user wants of an item, when that is not what the save says.
    pub(crate) fn wanted(&self, category: &str, item: &str) -> Option<bool>
    {
        if self.wanted.is_empty()
        {
            return None;
        }
        return self.wanted.get(&(category.to_string(), item.to_string())).copied();
    }

    /// Keep up with a save that a panel shows: another one drops the marks, and
    /// so does what the save says by now of an item. `None` stands for an item
    /// the panel does not know.
    pub(crate) fn follow_shown(&mut self, save: &SaveLabel, is_done: impl Fn(&str, &str) -> Option<bool>)
    {
        self.follow_save(save);
        self.wanted.retain(|(category, item), done| return is_done(category, item) != Some(*done));
    }

    /// Drop the marks when another save is shown.
    fn follow_save(&mut self, save: &SaveLabel)
    {
        self.written.take_if(|written| return !is_same_save(&written.place, &save.place));
        match &self.save
        {
            None => {}
            Some(known) if known == save => {}
            Some(known) if is_same_save(&known.place, &save.place) => self.save = Some(save.clone()),
            Some(_) => self.clear(),
        }
    }

    /// Keep up with a save that was read again: another save drops the marks,
    /// and an item the game has changed since needs none.
    pub(crate) fn follow(&mut self, save: &SaveLabel, progress: &ProgressLayout, report: &ProgressReport)
    {
        self.follow_save(save);
        self.wanted.retain(|(category, item), done| {
            let index = progress.categories.iter().position(|known| return known.id == *category);
            let place = index.and_then(|index| {
                let items = &progress.categories.get(index)?.items;
                return Some((index, items.iter().position(|known| return known.id == *item)?));
            });
            let state = place.and_then(|(category, item)| {
                return report.categories.get(category)?.item_states.get(item).copied().flatten();
            });
            return state == Some(!*done);
        });
    }

    /// Take one wish back.
    pub(crate) fn drop_wish(&mut self, category: &str, item: &str)
    {
        self.wanted.remove(&(category.to_string(), item.to_string()));
    }

    /// Drop what is not written yet.
    pub(crate) fn clear(&mut self)
    {
        self.save = None;
        self.wanted.clear();
    }

    pub(crate) fn count(&self) -> usize
    {
        return self.wanted.len();
    }

    pub(crate) fn save(&self) -> Option<&SaveLabel>
    {
        return self.save.as_ref();
    }

    pub(crate) fn as_marks(&self) -> Vec<ItemMark>
    {
        return self
            .wanted
            .iter()
            .map(|((category, item), done)| {
                return ItemMark { category: category.clone(), item: item.clone(), done: *done };
            })
            .collect();
    }
}

/// One item the user clicked, with what they want of it.
#[derive(Clone)]
pub(crate) struct MarkWish
{
    pub(crate) category: String,
    pub(crate) item: String,
    pub(crate) wish: Wish,
}

/// What an item is to be, and what the save says it is.
#[derive(Clone, Copy)]
pub(crate) struct Wish
{
    pub(crate) done: bool,
    pub(crate) is_done: bool,
}

/// Whether two reads are of one save: the same file, or the same save set, which
/// goes on from revision to revision.
pub(super) fn is_same_save(left: &SavePlace, right: &SavePlace) -> bool
{
    return match (left, right)
    {
        (SavePlace::File(left), SavePlace::File(right)) => left == right,
        (SavePlace::InSet(left), SavePlace::InSet(right)) => {
            left.game_root == right.game_root && left.set == right.set && left.file == right.file
        }
        (SavePlace::File(_), SavePlace::InSet(_)) | (SavePlace::InSet(_), SavePlace::File(_)) => false,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::path::PathBuf;

    fn label(path: &str) -> SaveLabel
    {
        return SaveLabel {
            place: PathBuf::from(path).into(),
            path: PathBuf::from(path),
            origin: String::new(),
            is_picked: true,
            doubt: None,
        };
    }

    #[test]
    fn a_wish_the_save_fulfils_is_no_mark()
    {
        let mut marks = SaveMarks::default();
        let save = label("X:/one");
        marks.want(&save, "cds", "1", Wish { done: true, is_done: false });
        assert_eq!(marks.wanted("cds", "1"), Some(true));
        marks.want(&save, "cds", "1", Wish { done: false, is_done: false });
        assert_eq!(marks.count(), 0);
    }

    #[test]
    fn a_wish_the_game_fulfilled_meanwhile_is_gone()
    {
        let mut marks = SaveMarks::default();
        let save = label("X:/one");
        for item in ["1", "2", "3"]
        {
            marks.want(&save, "cds", item, Wish { done: true, is_done: false });
        }
        marks.follow_shown(&save, |_, item| return match item
        {
            "1" => Some(true),
            "2" => Some(false),
            _ => None,
        });
        assert_eq!(["1", "2", "3"].map(|item| return marks.wanted("cds", item)), [None, Some(true), Some(true)]);
    }

    #[test]
    fn marks_belong_to_one_save()
    {
        let mut marks = SaveMarks::default();
        marks.want(&label("X:/one"), "cds", "1", Wish { done: true, is_done: false });
        marks.want(&label("X:/two"), "cds", "2", Wish { done: true, is_done: false });
        assert_eq!(marks.as_marks().len(), 1);
        assert_eq!(marks.wanted("cds", "1"), None);
    }
}
