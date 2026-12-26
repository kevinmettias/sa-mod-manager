//! Test harness for the Saints Row 2 codecs, as the package's module runs them.

#[cfg(test)]
mod vpp
{
    pub(super) use sa_mod_manager_volition_codecs::saints_row_2::vpp::effective_file_source;
}

#[cfg(test)]
mod tests;
