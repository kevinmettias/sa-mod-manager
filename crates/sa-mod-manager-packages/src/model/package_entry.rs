pub struct Entry
{
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
