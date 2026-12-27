use crate::prelude::*;

#[derive(Default)]
pub struct EntryClassificationState
{
    pub readmes: Vec<String>,
    pub component_paths: BTreeSet<Component>,
    pub(crate) option_roots: BTreeSet<String>,
    pub(crate) context_hints: BTreeSet<String>,
    pub risks: BTreeSet<String>,
}
