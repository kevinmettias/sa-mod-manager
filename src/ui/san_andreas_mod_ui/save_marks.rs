//! Checklist items the user wants done or not done in the save, collected until
//! they are written there together.

use super::BTreeMap;
use super::save_source::{SaveLabel, SavePlace};
use crate::capabilities::progress::{ItemMark, ProgressLayout, ProgressReport};

/// The marks for one save. The checklist and the map share them.
#[derive(Default)]
pub(in crate::ui) struct SaveMarks
{
    save: Option<SaveLabel>,
    wanted: BTreeMap<(String, String), bool>,
}

impl SaveMarks
{
    /// Ask for an item to be `done` in `save`; asking for what the save says
    /// already takes the wish back.
    pub(in crate::ui) fn want(&mut self, save: &SaveLabel, category: &str, item: &str, wish: Wish)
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
    pub(in crate::ui) fn wanted(&self, category: &str, item: &str) -> Option<bool>
    {
        if self.wanted.is_empty()
        {
            return None;
        }
        return self.wanted.get(&(category.to_string(), item.to_string())).copied();
    }

    /// Drop the marks when another save is shown.
    pub(in crate::ui) fn follow_save(&mut self, save: &SaveLabel)
    {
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
    pub(in crate::ui) fn follow(&mut self, save: &SaveLabel, progress: &ProgressLayout, report: &ProgressReport)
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

    pub(in crate::ui) fn clear(&mut self)
    {
        self.save = None;
        self.wanted.clear();
    }

    pub(in crate::ui) fn count(&self) -> usize
    {
        return self.wanted.len();
    }

    pub(in crate::ui) fn save(&self) -> Option<&SaveLabel>
    {
        return self.save.as_ref();
    }

    pub(in crate::ui) fn as_marks(&self) -> Vec<ItemMark>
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

/// What an item is to be, and what the save says it is.
#[derive(Clone, Copy)]
pub(in crate::ui) struct Wish
{
    pub(in crate::ui) done: bool,
    pub(in crate::ui) is_done: bool,
}

/// Whether two reads are of one save: the same file, or the same save set, which
/// goes on from revision to revision.
fn is_same_save(left: &SavePlace, right: &SavePlace) -> bool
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
    fn marks_belong_to_one_save()
    {
        let mut marks = SaveMarks::default();
        marks.want(&label("X:/one"), "cds", "1", Wish { done: true, is_done: false });
        marks.want(&label("X:/two"), "cds", "2", Wish { done: true, is_done: false });
        assert_eq!(marks.as_marks().len(), 1);
        assert_eq!(marks.wanted("cds", "1"), None);
    }
}
