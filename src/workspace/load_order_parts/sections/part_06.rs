
    fn matchable(values: &[&str]) -> Vec<MatchableMod>
    {
        return values
            .iter()
            .map(|value| MatchableMod {
                id: value.to_string(),
                haystack: normalize_match_text(value),
            })
            .collect();
    }
