
    /// The ordering links a fixture rule declares.
    struct LootLinks<'a>
    {
        after: &'a [&'a str],
        before: &'a [&'a str],
        required: &'a [&'a str],
    }
