//! The edits staged in the Save Editor, and the steps that can be undone.

use super::SaveEditorRow;
use std::collections::BTreeMap;

/// How many steps can be undone.
const KEPT_STEPS: usize = 200;

/// What was staged for one address before and after a step; `None` stands for
/// the value the save has.
struct StagedChange
{
    address: String,
    before: Option<String>,
    after: Option<String>,
}

/// What one undo takes back.
struct StagedStep
{
    label: String,
    changes: Vec<StagedChange>,
}

/// The field being typed into or dragged.
struct OpenField
{
    address: String,
    /// The last step is this field's, so the next change joins it.
    has_step: bool,
}

/// What the user did to a protected save. Nothing of it is staged before they
/// say that the save may be changed.
pub(crate) struct HeldBack
{
    label: String,
    wanted: Vec<(String, Option<String>)>,
}

/// New values by address, not written yet.
#[derive(Default)]
pub(crate) struct StagedEdits
{
    is_protected: bool,
    held: Option<HeldBack>,
    values: BTreeMap<String, String>,
    done: Vec<StagedStep>,
    undone: Vec<StagedStep>,
    open: Option<OpenField>,
    revision: u64,
    regrouped: u64,
}

impl StagedEdits
{
    pub(crate) fn get(&self, address: &str) -> Option<&str>
    {
        return self.values.get(address).map(String::as_str);
    }

    pub(crate) fn contains(&self, address: &str) -> bool
    {
        return self.values.contains_key(address);
    }

    /// Say whether the save is protected, so that no change of it is staged and
    /// what the user tried is kept for their answer. The steps that were undone
    /// go with it: doing one again would change the save by a single key.
    pub(crate) fn protect(&mut self, is_protected: bool)
    {
        if is_protected && !self.is_protected && self.values.is_empty()
        {
            self.done.clear();
            self.undone.clear();
        }
        self.is_protected = is_protected;
    }

    pub(crate) fn is_protected(&self) -> bool
    {
        return self.is_protected;
    }

    /// Whether something was just tried on the protected save.
    pub(crate) fn has_held(&self) -> bool
    {
        return self.held.is_some();
    }

    pub(crate) fn take_held(&mut self) -> Option<HeldBack>
    {
        return self.held.take();
    }

    /// Stage what was held back; returns what it is called.
    pub(crate) fn stage_held(&mut self, held: HeldBack) -> Option<String>
    {
        let HeldBack { label, wanted } = held;
        return (self.change_all(&label, wanted) > 0).then_some(label);
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize
    {
        return self.values.len();
    }

    pub(crate) fn is_empty(&self) -> bool
    {
        return self.values.is_empty();
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &str)>
    {
        return self.values.iter().map(|(address, value)| return (address.as_str(), value.as_str()));
    }

    /// Grows with every change, so that what is worked out from the edits is
    /// worked out once.
    pub(crate) fn revision(&self) -> u64
    {
        return self.revision;
    }

    /// Grows only when the edits changed in another way than by editing one
    /// field: with undo, redo, a preset, values of another save or discarding.
    /// A list of the edited fields can move its rows then, and not before.
    pub(crate) fn regrouped(&self) -> u64
    {
        return self.regrouped;
    }

    /// Whether this field is the one being typed into or dragged.
    pub(crate) fn is_open(&self, address: &str) -> bool
    {
        return self.open.as_ref().is_some_and(|open| return open.address == address);
    }

    /// [`Self::change_with`] for a field that changes alone.
    #[cfg(test)]
    pub(crate) fn change(&mut self, address: &str, value: Option<String>)
    {
        self.change_with(address, value, Vec::new());
    }

    /// Have a field hold `value`, and those that go `along` with it.
    pub(crate) fn hold(&mut self, row: &SaveEditorRow, along: &[&SaveEditorRow], value: &str)
    {
        let along = along.iter().map(|other| return (other.address.clone(), other.staged(value))).collect();
        self.change_with(&row.address, row.staged(value), along);
    }

    /// Give a field back the value the save has, and those that go `along` with
    /// it, as a step of its own.
    pub(crate) fn take_back(&mut self, row: &SaveEditorRow, along: &[&SaveEditorRow])
    {
        self.close_step();
        self.change_with(&row.address, None, along.iter().map(|other| return (other.address.clone(), None)).collect());
        self.close_step();
    }

    /// Stage a value for one field, or its own value again with `None`, and for
    /// those that change `along`. Until [`Self::close_step`], further changes of
    /// the same field join this step.
    pub(crate) fn change_with(&mut self, address: &str, value: Option<String>, along: Vec<(String, Option<String>)>)
    {
        if self.values.get(address) == value.as_ref()
        {
            return;
        }
        if self.is_protected
        {
            let wanted = std::iter::once((address.to_string(), value)).chain(along).collect();
            self.held = Some(HeldBack { label: address.to_string(), wanted });
            return;
        }
        let joins = self.open.as_ref().is_some_and(|open| return open.has_step && open.address == address);
        self.undone.clear();
        let joined = self.done.pop_if(|_| return joins).map(|step| return step.changes).unwrap_or_default();
        let mut changes = Vec::new();
        for (address, after) in std::iter::once((address.to_string(), value)).chain(along)
        {
            let now = self.values.get(&address).cloned();
            let before = joined.iter().find(|change| return change.address == address).map_or(now, |change| return change.before.clone());
            self.put(&address, after.clone());
            if before != after
            {
                changes.push(StagedChange { address, before, after });
            }
        }
        let has_step = !changes.is_empty();
        self.open = Some(OpenField { address: address.to_string(), has_step });
        if has_step
        {
            self.keep(StagedStep { label: address.to_string(), changes });
        }
    }

    /// Stage many fields as one step; returns how many of them it changed.
    pub(crate) fn change_all(
        &mut self,
        label: &str,
        wanted: impl IntoIterator<Item = (String, Option<String>)>,
    ) -> usize
    {
        self.close_step();
        if self.is_protected
        {
            let wanted: Vec<_> = wanted.into_iter().filter(|(address, value)| return self.values.get(address) != value.as_ref()).collect();
            self.held = (!wanted.is_empty()).then(|| return HeldBack { label: label.to_string(), wanted });
            return 0;
        }
        let mut changes = Vec::new();
        for (address, after) in wanted
        {
            let before = self.values.get(&address).cloned();
            if before == after
            {
                continue;
            }
            self.put(&address, after.clone());
            changes.push(StagedChange { address, before, after });
        }
        let count = changes.len();
        if count > 0
        {
            self.regroup();
            self.undone.clear();
            self.keep(StagedStep { label: label.to_string(), changes });
        }
        return count;
    }

    /// Take every edit back, as a step that can be undone too.
    pub(crate) fn discard_all(&mut self) -> usize
    {
        let all: Vec<(String, Option<String>)> = self.values.keys().map(|address| return (address.clone(), None)).collect();
        return self.change_all("discarding all edits", all);
    }

    /// The field is left: what is typed next is a step of its own.
    pub(crate) fn close_step(&mut self)
    {
        self.open = None;
    }

    /// Take the last step back; returns what it was.
    pub(crate) fn undo(&mut self) -> Option<String>
    {
        self.close_step();
        let step = self.done.pop()?;
        self.regroup();
        for change in step.changes.iter().rev()
        {
            self.put(&change.address, change.before.clone());
        }
        let label = step.label.clone();
        self.undone.push(step);
        return Some(label);
    }

    /// Do the step that was taken back last; returns what it was.
    pub(crate) fn redo(&mut self) -> Option<String>
    {
        self.close_step();
        let step = self.undone.pop()?;
        self.regroup();
        for change in &step.changes
        {
            self.put(&change.address, change.after.clone());
        }
        let label = step.label.clone();
        self.done.push(step);
        return Some(label);
    }

    pub(crate) fn undo_label(&self) -> Option<&str>
    {
        return self.done.last().map(|step| return step.label.as_str());
    }

    pub(crate) fn redo_label(&self) -> Option<&str>
    {
        return self.undone.last().map(|step| return step.label.as_str());
    }

    /// Start over with another save: nothing staged, nothing to undo.
    pub(crate) fn reset(&mut self)
    {
        *self = Self {
            is_protected: self.is_protected,
            revision: self.revision.wrapping_add(1),
            regrouped: self.regrouped.wrapping_add(1),
            ..Self::default()
        };
    }

    fn regroup(&mut self)
    {
        self.regrouped = self.regrouped.wrapping_add(1);
    }

    fn put(&mut self, address: &str, value: Option<String>)
    {
        self.revision = self.revision.wrapping_add(1);
        match value
        {
            Some(value) => self.values.insert(address.to_string(), value),
            None => self.values.remove(address),
        };
    }

    fn keep(&mut self, step: StagedStep)
    {
        self.done.push(step);
        if self.done.len() > KEPT_STEPS
        {
            self.done.remove(0);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn staged(edits: &StagedEdits) -> Vec<(&str, &str)>
    {
        return edits.iter().collect();
    }

    fn some(value: &str) -> Option<String>
    {
        return Some(value.to_string());
    }

    #[test]
    fn a_protected_save_keeps_what_was_tried_for_the_answer()
    {
        let mut edits = StagedEdits::default();
        edits.change("money", some("1"));
        edits.undo();
        edits.protect(true);
        assert_eq!(edits.redo(), None, "a key changes nothing either");
        edits.change_with("money", some("7"), vec![("shown_money".to_string(), some("7"))]);
        assert!(edits.is_empty() && edits.has_held() && edits.undo_label().is_none());
        let held = edits.take_held().expect("it waits");
        edits.protect(false);
        assert_eq!(edits.stage_held(held).as_deref(), Some("money"));
        assert_eq!(staged(&edits), [("money", "7"), ("shown_money", "7")]);

        edits.discard_all();
        edits.protect(true);
        assert_eq!(edits.change_all("preset rich", [("money".to_string(), some("9"))]), 0);
        assert!(edits.is_empty() && edits.take_held().is_some());
        assert_eq!(edits.change_all("preset of nothing", [("money".to_string(), None)]), 0);
        assert!(!edits.has_held(), "it would change nothing");
    }

    #[test]
    fn fields_that_change_together_are_one_step()
    {
        let mut edits = StagedEdits::default();
        for typed in ["1", "12"]
        {
            edits.change_with("money", some(typed), vec![("shown_money".to_string(), some(typed))]);
        }
        assert_eq!(staged(&edits), [("money", "12"), ("shown_money", "12")]);
        assert_eq!(edits.undo().as_deref(), Some("money"));
        assert!(edits.is_empty());
        edits.redo();
        assert_eq!(edits.len(), 2);
        edits.change_with("money", None, vec![("shown_money".to_string(), None)]);
        assert!(edits.is_empty(), "both have the save's own value again");
        edits.undo();
        assert_eq!(edits.len(), 2);
    }

    #[test]
    fn typing_into_one_field_is_one_step()
    {
        let mut edits = StagedEdits::default();
        for typed in ["1", "12", "123"]
        {
            edits.change("money", some(typed));
        }
        edits.close_step();
        edits.change("money", some("9"));

        assert_eq!(edits.undo().as_deref(), Some("money"));
        assert_eq!(staged(&edits), [("money", "123")]);
        assert_eq!(edits.undo().as_deref(), Some("money"));
        assert!(edits.is_empty());
        assert_eq!(edits.undo(), None);

        edits.redo();
        edits.redo();
        assert_eq!(staged(&edits), [("money", "9")]);
        assert_eq!(edits.redo(), None);
    }

    #[test]
    fn typing_the_old_value_again_leaves_no_step()
    {
        let mut edits = StagedEdits::default();
        edits.change("money", some("1"));
        edits.change("money", None);
        assert!(edits.is_empty() && edits.is_open("money"));
        assert_eq!(edits.undo_label(), None);

        edits.change("money", some("1"));
        edits.close_step();
        for typed in ["2", "1", "3"]
        {
            edits.change("money", some(typed));
        }
        edits.undo();
        assert_eq!(staged(&edits), [("money", "1")], "the step before stays one of its own");
    }

    #[test]
    fn many_fields_staged_together_are_undone_together()
    {
        let mut edits = StagedEdits::default();
        edits.change("health", some("50"));
        let wanted = [("health".to_string(), some("100")), ("armour".to_string(), some("100")), ("cash".to_string(), None)];
        assert_eq!(edits.change_all("preset Healthy", wanted), 2, "cash was not staged and stays so");
        assert_eq!(edits.undo_label(), Some("preset Healthy"));

        edits.undo();
        assert_eq!(staged(&edits), [("health", "50")]);
        assert_eq!(edits.redo_label(), Some("preset Healthy"));
        edits.redo();
        assert_eq!(staged(&edits), [("armour", "100"), ("health", "100")]);
    }

    #[test]
    fn only_a_step_over_many_fields_regroups_them()
    {
        let mut edits = StagedEdits::default();
        edits.change("health", some("50"));
        edits.change("health", None);
        edits.close_step();
        edits.change("armour", some("50"));
        assert_eq!(edits.change_all("preset Healthy", [("armour".to_string(), some("50"))]), 0);
        assert_eq!(edits.regrouped(), 0);

        edits.undo();
        edits.redo();
        edits.change_all("preset Healthy", [("armour".to_string(), some("100"))]);
        edits.discard_all();
        assert_eq!(edits.regrouped(), 4);
    }

    #[test]
    fn a_new_change_forgets_what_was_undone()
    {
        let mut edits = StagedEdits::default();
        edits.change("health", some("50"));
        edits.undo();
        edits.change("armour", some("10"));
        assert_eq!(edits.redo_label(), None);
        assert_eq!(staged(&edits), [("armour", "10")]);
    }

    #[test]
    fn discarding_can_be_undone_and_another_save_starts_clean()
    {
        let mut edits = StagedEdits::default();
        edits.change("health", some("50"));
        edits.change("armour", some("10"));
        assert_eq!(edits.discard_all(), 2);
        assert!(edits.is_empty());
        edits.undo();
        assert_eq!(edits.len(), 2);

        let before = edits.revision();
        edits.reset();
        assert!(edits.is_empty() && edits.undo_label().is_none());
        assert_ne!(edits.revision(), before);
    }
}
