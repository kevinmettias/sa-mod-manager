//! What the search over everything remembers while it is open.

use super::ManagerWindow;

#[derive(Debug, Default)]
pub(crate) struct FinderState
{
    pub(crate) is_open: bool,
    pub(crate) search: String,
    /// Which line Enter follows, counted from the top.
    pub(crate) chosen: usize,
    /// What that line leads to, once the user chose it. The checklist and the
    /// values are read while the search is open, and then the lines move.
    pub(crate) chosen_goal: Option<String>,
    /// The chosen line was reached with the keys and has to be in sight.
    pub(crate) was_moved: bool,
    /// What it led to before, the last one first.
    pub(crate) recent: Vec<String>,
}

impl ManagerWindow
{
    /// Open the search with its field empty.
    pub(crate) fn open_finder(&mut self)
    {
        let recent = std::mem::take(&mut self.finder.recent);
        self.finder = FinderState { is_open: true, recent, ..FinderState::default() };
    }

    /// The search does not open over a question or over edits of a save.
    pub(crate) fn can_find(&self) -> bool
    {
        return !self.is_asking() && !self.save_editor.open;
    }
}
