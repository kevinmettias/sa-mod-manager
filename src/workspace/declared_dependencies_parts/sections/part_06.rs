
    /// One mod config with Fabric metadata declaring `depends`/`breaks`.
    /// The dependency lists a fixture mod declares.
    struct ModLinks<'a>
    {
        depends: &'a [&'a str],
        breaks: &'a [&'a str],
    }
