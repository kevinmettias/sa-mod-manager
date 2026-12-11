
    fn edge_set(batch: &LootRuleBatch) -> BTreeSet<(String, String)>
    {
        return batch
            .constraints
            .iter()
            .map(|constraint| (constraint.before.clone(), constraint.after.clone()))
            .collect();
    }
