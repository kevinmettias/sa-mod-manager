
    fn loot_rule(name: &str, links: LootLinks<'_>, group: Option<&str>) -> LootPluginRule
    {
        return LootPluginRule {
            name: name.to_string(),
            after: links.after.iter().map(|value| value.to_string()).collect(),
            before: links.before.iter().map(|value| value.to_string()).collect(),
            required: links.required.iter().map(|value| value.to_string()).collect(),
            group: group.map(|value| value.to_string()),
        };
    }
