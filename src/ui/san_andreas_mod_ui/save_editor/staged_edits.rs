//! The edits staged in the Save Editor, and the steps that can be undone.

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

/// New values by address, not written yet.
#[derive(Default)]
pub(in crate::ui) struct StagedEdits
{
    values: BTreeMap<String, String>,
    done: Vec<StagedStep>,
    undone: Vec<StagedStep>,
    open: Option<OpenField>,
    revision: u64,
    regrouped: u64,
}

impl StagedEdits
{
    pub(in crate::ui) fn get(&self, address: &str) -> Option<&str>
    {
        return self.values.get(address).map(String::as_str);
    }

    pub(in crate::ui) fn contains(&self, address: &str) -> bool
    {
        return self.values.contains_key(address);
    }

    pub(in crate::ui) fn len(&self) -> usize
    {
        return self.values.len();
    }

    pub(in crate::ui) fn is_empty(&self) -> bool
    {
        return self.values.is_empty();
    }

    pub(in crate::ui) fn iter(&self) -> impl Iterator<Item = (&str, &str)>
    {
        return self.values.iter().map(|(address, value)| return (address.as_str(), value.as_str()));
    }

    /// Grows with every change, so that what is worked out from the edits is
    /// worked out once.
    pub(in crate::ui) fn revision(&self) -> u64
    {
        return self.revision;
    }

    /// Grows only when the edits changed in another way than by editing one
    /// field: with undo, redo, a preset, values of another save or discarding.
    /// A list of the edited fields can move its rows then, and not before.
    pub(in crate::ui) fn regrouped(&self) -> u64
    {
        return self.regrouped;
    }

    /// Whether this field is the one being typed into or dragged.
    pub(in crate::ui) fn is_open(&self, address: &str) -> bool
    {
        return self.open.as_ref().is_some_and(|open| return open.address == address);
    }

    /// Stage a value for one field, or its own value again with `None`. Until
    /// [`Self::close_step`], further changes of the same field join this step.
    pub(in crate::ui) fn change(&mut self, address: &str, value: Option<String>)
    {
        let before = self.values.get(address).cloned();
        if before == value
        {
            return;
        }
        let joins = self.open.as_ref().is_some_and(|open| return open.has_step && open.address == address);
        self.put(address, value.clone());
        self.undone.clear();
        let before = match self.done.pop_if(|_| return joins)
        {
            Some(step) => step.changes.into_iter().next().and_then(|change| return change.before),
            None => before,
        };
        let has_step = before != value;
        self.open = Some(OpenField { address: address.to_string(), has_step });
        if has_step
        {
            self.keep(StagedStep {
                label: address.to_string(),
                changes: vec![StagedChange { address: address.to_string(), before, after: value }],
            });
        }
    }

    /// Stage many fields as one step; returns how many of them it changed.
    pub(in crate::ui) fn change_all(
        &mut self,
        label: &str,
        wanted: impl IntoIterator<Item = (String, Option<String>)>,
    ) -> usize
    {
        self.close_step();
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
    pub(in crate::ui) fn discard_all(&mut self) -> usize
    {
        let all: Vec<(String, Option<String>)> = self.values.keys().map(|address| return (address.clone(), None)).collect();
        return self.change_all("discarding all edits", all);
    }

    /// The field is left: what is typed next is a step of its own.
    pub(in crate::ui) fn close_step(&mut self)
    {
        self.open = None;
    }

    /// Take the last step back; returns what it was.
    pub(in crate::ui) fn undo(&mut self) -> Option<String>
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
    pub(in crate::ui) fn redo(&mut self) -> Option<String>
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

    pub(in crate::ui) fn undo_label(&self) -> Option<&str>
    {
        return self.done.last().map(|step| return step.label.as_str());
    }

    pub(in crate::ui) fn redo_label(&self) -> Option<&str>
    {
        return self.undone.last().map(|step| return step.label.as_str());
    }

    /// Start over with another save: nothing staged, nothing to undo.
    pub(in crate::ui) fn reset(&mut self)
    {
        *self = Self {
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
