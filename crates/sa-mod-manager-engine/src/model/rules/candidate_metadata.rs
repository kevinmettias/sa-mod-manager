use crate::prelude::*;

pub(crate) struct CandidateMetadata
{
    pub component_paths: BTreeSet<Component>,
    pub notes: BTreeSet<String>,
}
