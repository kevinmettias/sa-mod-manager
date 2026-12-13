
    fn matchable_mod(values: &[&str]) -> Vec<MatchableMod>
    {
        return values
            .iter()
            .map(|value| MatchableMod {
                id: value.to_string(),
                haystack: normalize_match_text(value),
                active: true,
            })
            .collect();
    }
