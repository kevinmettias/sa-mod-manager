pub(crate) struct Entry
{
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) is_dir: bool,
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
