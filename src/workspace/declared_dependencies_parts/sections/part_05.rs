
    /// How one mod config's metadata document declares its dependencies.
    struct DeclaredFixture<'a>
    {
        metadata_id: &'a str,
        format: &'a str,
        depends: &'a [&'a str],
        /// `requires` entries carrying a version predicate.
        versioned_depends: &'a [(&'a str, &'a str)],
        breaks: &'a [&'a str],
    }
