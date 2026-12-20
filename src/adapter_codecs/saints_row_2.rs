//! Test harness for the Saints Row 2 codecs now owned by the builtin-codecs crate.

#[cfg(test)]
mod vpp
{
    pub(super) use sa_mod_manager_builtin_codecs::effective_file_source;
}

#[cfg(test)]
mod tests;
