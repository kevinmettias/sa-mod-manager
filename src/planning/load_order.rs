use crate::prelude::*;

/// One ordering edge between two packages: `before` must load earlier than
/// `after`. Adapters translate their own vocabulary (ModLoader priorities,
/// plugin masters, dependency metadata) into these edges, so the solver is the
/// same for every game.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct LoadOrderConstraint
{
    pub(crate) id: String,
    pub(crate) before: String,
    pub(crate) after: String,
    pub(crate) reason: String,
    pub(crate) evidence: String,
    /// `catalog`, `mod-config`, `readme`, `user` or an external tool name.
    pub(crate) source: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct OrderSolution
{
    /// Every input id, in the order that satisfies the constraints. When a
    /// cycle exists the nodes outside it keep their computed order and the
    /// cycle members are appended in their original order.
    pub(crate) order: Vec<String>,
    /// Ids involved in an unsatisfiable cycle; empty when the order is valid.
    pub(crate) cycle: Vec<String>,
    /// Constraint ids whose edge was established between two present mods.
    pub(crate) applied: Vec<String>,
}

/// Resolve ordering edges with a stable topological sort: among nodes with no
/// remaining predecessor, the one earliest in `ordered_ids` wins, so a profile
/// with no constraints is unchanged and unrelated mods keep their positions.
pub(crate) fn solve_load_order(
    ordered_ids: &[String],
    constraints: &[LoadOrderConstraint],
) -> OrderSolution
{
    let position: BTreeMap<&str, usize> = ordered_ids
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();
    let mut edges: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut applied = Vec::new();
    for constraint in constraints
    {
        let (Some(&before), Some(&after)) = (
            position.get(constraint.before.as_str()),
            position.get(constraint.after.as_str()),
        ) else {
            continue;
        };
        if before == after
        {
            continue;
        }
        edges.insert((before, after));
        applied.push(constraint.id.clone());
    }

    let count = ordered_ids.len();
    let mut indegree = vec![0usize; count];
    for &(_, to) in &edges
    {
        indegree[to] += 1;
    }
    let mut emitted = vec![false; count];
    let mut order = Vec::with_capacity(count);
    while order.len() < count
    {
        let Some(next) = (0..count).find(|&index| !emitted[index] && indegree[index] == 0) else {
            break;
        };
        emitted[next] = true;
        order.push(ordered_ids[next].clone());
        for &(from, to) in &edges
        {
            if from == next && !emitted[to]
            {
                indegree[to] = indegree[to].saturating_sub(1);
            }
        }
    }

    let mut cycle = Vec::new();
    for index in 0..count
    {
        if !emitted[index]
        {
            cycle.push(ordered_ids[index].clone());
            order.push(ordered_ids[index].clone());
        }
    }
    return OrderSolution {
        order,
        cycle,
        applied,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn ids(values: &[&str]) -> Vec<String>
    {
        return values.iter().map(|value| value.to_string()).collect();
    }

    fn constraint(id: &str, before: &str, after: &str) -> LoadOrderConstraint
    {
        return LoadOrderConstraint {
            id: id.to_string(),
            before: before.to_string(),
            after: after.to_string(),
            reason: "test".to_string(),
            evidence: "test".to_string(),
            source: "user".to_string(),
        };
    }

    #[test]
    fn no_constraints_keep_the_current_order()
    {
        let ordered = ids(&["a", "b", "c"]);
        let solution = solve_load_order(&ordered, &[]);
        assert_eq!(solution.order, ordered);
        assert!(solution.cycle.is_empty());
    }

    #[test]
    fn constraints_reorder_with_a_stable_tiebreak()
    {
        let ordered = ids(&["rosa", "unrelated", "proper-fixes"]);
        let solution = solve_load_order(
            &ordered,
            &[constraint("rosa-above", "proper-fixes", "rosa")],
        );
        // rosa must follow proper-fixes; "unrelated" keeps its own slot.
        assert_eq!(solution.order, ids(&["unrelated", "proper-fixes", "rosa"]));
        assert_eq!(solution.applied, vec!["rosa-above".to_string()]);
    }

    #[test]
    fn cycles_are_reported_and_do_not_loop_forever()
    {
        let ordered = ids(&["a", "b"]);
        let solution = solve_load_order(
            &ordered,
            &[constraint("one", "a", "b"), constraint("two", "b", "a")],
        );
        assert_eq!(solution.cycle, ordered);
        assert_eq!(solution.order.len(), 2);
    }

    #[test]
    fn constraints_with_missing_mods_are_not_applied()
    {
        let ordered = ids(&["a"]);
        let solution = solve_load_order(&ordered, &[constraint("gone", "a", "missing")]);
        assert!(solution.applied.is_empty());
        assert_eq!(solution.order, ordered);
    }
}
