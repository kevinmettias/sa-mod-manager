// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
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
    /// unresolved nodes (cycle members plus whatever they block) are appended
    /// in their original order.
    pub(crate) order: Vec<String>,
    /// Ids involved in an unsatisfiable cycle; empty when the order is valid.
    pub(crate) cycle: Vec<String>,
    /// Ids Kahn could not emit because they depend on a cycle: placed after it
    /// in original order, but not cycle members themselves.
    pub(crate) blocked: Vec<String>,
    /// Constraint ids whose edge was satisfied by the emitted order.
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
    }

    let count = ordered_ids.len();
    let mut indegree = vec![0usize; count];
    for &(_, to) in &edges
    {
        if let Some(degree) = indegree.get_mut(to)
        {
            *degree = degree.saturating_add(1);
        }
    }
    let mut emitted = vec![false; count];
    let mut order = Vec::with_capacity(count);
    while order.len() < count
    {
        let ready = emitted
            .iter()
            .zip(&indegree)
            .position(|(&done, &degree)| !done && degree == 0);
        let Some(next) = ready else {
            break;
        };
        let (Some(done), Some(id)) = (emitted.get_mut(next), ordered_ids.get(next)) else {
            break;
        };
        *done = true;
        order.push(id.clone());
        for &(_, to) in edges.iter().filter(|&&(from, _)| from == next)
        {
            if emitted.get(to) == Some(&false)
                && let Some(degree) = indegree.get_mut(to)
            {
                *degree = degree.saturating_sub(1);
            }
        }
    }

    // Nodes Kahn cannot emit are a cycle plus whatever is blocked behind it.
    // Only a node that can reach itself is a cycle member; naming the blocked
    // dependants as cycles made the diagnostic overstate the problem. They are
    // appended to the order in their original order.
    let mut cyclic = vec![false; count];
    let mut cycle = Vec::new();
    let mut blocked = Vec::new();
    let unresolved = ordered_ids.iter().zip(&emitted).zip(cyclic.iter_mut()).enumerate();
    for (index, ((id, &done), in_cycle)) in unresolved
    {
        if done
        {
            continue;
        }
        if is_reaching_itself(index, &edges, &emitted)
        {
            *in_cycle = true;
            cycle.push(id.clone());
        }
        else
        {
            blocked.push(id.clone());
        }
        order.push(id.clone());
    }
    // `applied` means the emitted order actually satisfies the constraint.
    // An edge touching a cycle is unsatisfiable even if the appended order
    // happens to put its endpoints that way round.
    let final_position: BTreeMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();
    let mut applied = Vec::new();
    for constraint in constraints
    {
        let (Some(&before), Some(&after)) = (
            final_position.get(constraint.before.as_str()),
            final_position.get(constraint.after.as_str()),
        ) else {
            continue;
        };
        let (Some(&original_before), Some(&original_after)) = (
            position.get(constraint.before.as_str()),
            position.get(constraint.after.as_str()),
        ) else {
            continue;
        };
        let cyclic_edge = cyclic.get(original_before) == Some(&true)
            || cyclic.get(original_after) == Some(&true);
        if !cyclic_edge && before < after
        {
            applied.push(constraint.id.clone());
        }
    }
    return OrderSolution {
        order,
        cycle,
        blocked,
        applied,
    };
}

/// Whether a node can reach itself through edges among nodes Kahn did not
/// emit. The graphs are small (one node per enabled mod), so a depth-first
/// probe per unresolved node is cheaper to read than a full SCC pass.
fn is_reaching_itself(start: usize, edges: &BTreeSet<(usize, usize)>, emitted: &[bool]) -> bool
{
    let mut stack: Vec<usize> = edges
        .iter()
        .filter(|(from, _)| *from == start)
        .map(|(_, to)| *to)
        .collect();
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    while let Some(node) = stack.pop()
    {
        if node == start
        {
            return true;
        }
        if emitted.get(node).is_none_or(|&done| done)
        {
            continue;
        }
        if !seen.insert(node)
        {
            continue;
        }
        stack.extend(
            edges
                .iter()
                .filter(|(from, _)| *from == node)
                .map(|(_, to)| *to),
        );
    }
    return false;
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the ordering under judgment is what these name.
    const SAMPLE_ORDER_TWO: usize = 2;
    const SAMPLE_ORDER_THREE: usize = 3;
    const LCG_MULTIPLIER: u64 = 6364136223846793005;
    const LCG_INCREMENT: u64 = 1442695040888963407;
    const LCG_SHIFT: u32 = 33;
    const EVERY_FOURTH: u64 = 4;
    const SAMPLE_SEEDS: u64 = 50;
    const MIN_GENERATED: usize = 2;
    const GENERATED_SPREAD: u64 = 8;
    const THIRD_OFFSET: usize = 3;

    #[test]
    fn no_constraints_keep_the_current_order()
    {
        let ordered = id_list(&["a", "b", "c"]);
        let solution = solve_load_order(&ordered, &[]);
        assert_eq!(solution.order, ordered);
        assert!(solution.cycle.is_empty());
    }

    #[test]
    fn constraints_reorder_with_a_stable_tiebreak()
    {
        let ordered = id_list(&["rosa", "unrelated", "proper-fixes"]);
        let solution = solve_load_order(
            &ordered,
            &[load_constraint("rosa-above", "proper-fixes", "rosa")],
        );
        // rosa must follow proper-fixes; "unrelated" keeps its own slot.
        assert_eq!(solution.order, id_list(&["unrelated", "proper-fixes", "rosa"]));
        assert_eq!(solution.applied, vec!["rosa-above".to_string()]);
    }

    #[test]
    fn cycles_are_reported_and_do_not_loop_forever()
    {
        let ordered = id_list(&["a", "b"]);
        let solution = solve_load_order(
            &ordered,
            &[load_constraint("one", "a", "b"), load_constraint("two", "b", "a")],
        );
        assert_eq!(solution.cycle, ordered);
        assert_eq!(solution.order.len(), SAMPLE_ORDER_TWO);
    }

    #[test]
    fn a_blocked_node_behind_a_cycle_is_not_a_cycle_member()
    {
        let ordered = id_list(&["a", "b", "c"]);
        let solution = solve_load_order(
            &ordered,
            &[
                load_constraint("a-b", "a", "b"),
                load_constraint("b-a", "b", "a"),
                load_constraint("b-c", "b", "c"),
            ],
        );
        assert_eq!(solution.cycle, id_list(&["a", "b"]));
        assert_eq!(solution.blocked, id_list(&["c"]));
        assert!(
            !solution.cycle.contains(&"c".to_string()),
            "c is only blocked by the cycle, not in it"
        );
        assert_eq!(solution.order.len(), SAMPLE_ORDER_THREE);
        assert!(
            solution.applied.is_empty(),
            "no edge touching a cycle is applied: {:?}",
            solution.applied
        );
    }

    #[test]
    fn an_unrelated_edge_is_applied_next_to_a_cycle()
    {
        let ordered = id_list(&["a", "b", "c", "x", "y"]);
        let solution = solve_load_order(
            &ordered,
            &[
                load_constraint("a-b", "a", "b"),
                load_constraint("b-a", "b", "a"),
                load_constraint("x-y", "x", "y"),
            ],
        );
        assert_eq!(solution.cycle, id_list(&["a", "b"]));
        assert_eq!(solution.applied, vec!["x-y".to_string()]);
    }

    #[test]
    fn every_acyclic_random_graph_is_emitted_with_its_edges_satisfied()
    {
        for seed in 1..=SAMPLE_SEEDS
        {
            let mut state = seed;
            let count =
                MIN_GENERATED + (next_seed(&mut state) % GENERATED_SPREAD) as usize;
            let ordered: Vec<String> = (0..count).map(|index| format!("m{index}")).collect();
            let constraints = random_dag_edges(&ordered, &mut state);
            let solution = solve_load_order(&ordered, &constraints);
            assert!(solution.cycle.is_empty(), "seed {seed}");
            let position: BTreeMap<&str, usize> = solution
                .order
                .iter()
                .enumerate()
                .map(|(index, id)| (id.as_str(), index))
                .collect();
            for constraint in &constraints
            {
                let before = position
                    .get(constraint.before.as_str())
                    .expect("the order holds every constrained id");
                let after = position
                    .get(constraint.after.as_str())
                    .expect("the order holds every constrained id");
                assert!(before < after, "seed {seed}: {:?}", constraint);
            }
            assert_eq!(solution.applied.len(), constraints.len(), "seed {seed}");
            let repeated = solve_load_order(&ordered, &constraints);
            assert_eq!(solution.order, repeated.order, "same input, same order");
        }
    }

        /// Edges only point from a lower to a higher index: acyclic by
    /// construction, so any reported cycle is the solver's bug.
    fn random_dag_edges(ordered: &[String], state: &mut u64) -> Vec<LoadOrderConstraint>
    {
        let mut constraints = Vec::new();
        for (before, before_id) in ordered.iter().enumerate()
        {
            for (after, after_id) in ordered.iter().enumerate().skip(before.saturating_add(1))
            {
                if !next_seed(state).is_multiple_of(EVERY_FOURTH)
                {
                    continue;
                }
                let constraint_value_3 = load_constraint(
                    &format!("e{before}-{after}"),
                    before_id,
                    after_id,
                );
                constraints.push(constraint_value_3);
            }
        }
        return constraints;
    }

    const NODE_COUNT: usize = 5_000;
    const TIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(15);
    #[test]
    fn a_large_library_solves_completely_within_a_generous_bound()
    {
        let ordered: Vec<String> = (0..NODE_COUNT).map(|index| format!("m{index}")).collect();
        let mut constraints = Vec::new();
        for (index, (from, next)) in ordered.iter().zip(ordered.iter().skip(1)).enumerate()
        {
            let constraint_value_2 = load_constraint(&format!("chain{index}"), from, next);
            constraints.push(constraint_value_2);
            let skip_target = index
                .checked_add(THIRD_OFFSET)
                .and_then(|third_index| ordered.get(third_index));
            if let Some(third) = skip_target
            {
                let constraint_value = load_constraint(&format!("skip{index}"), from, third);
                constraints.push(constraint_value);
            }
        }
        let started = std::time::Instant::now();
        let solution = solve_load_order(&ordered, &constraints);
        let elapsed = started.elapsed();
        assert!(solution.cycle.is_empty());
        assert_eq!(solution.order.len(), NODE_COUNT);
        assert_eq!(solution.applied.len(), constraints.len());
        assert!(
            elapsed < TIME_LIMIT,
            "a {NODE_COUNT}-node solve took {elapsed:?}"
        );
    }

#[test]
    fn constraints_with_missing_mods_are_not_applied()
    {
        let ordered = id_list(&["a"]);
        let solution = solve_load_order(&ordered, &[load_constraint("gone", "a", "missing")]);
        assert!(solution.applied.is_empty());
        assert_eq!(solution.order, ordered);
    }

    fn id_list(values: &[&str]) -> Vec<String>
    {
        return values.iter().map(|value| value.to_string()).collect();
    }

    fn load_constraint(id: &str, before: &str, after: &str) -> LoadOrderConstraint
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

    fn next_seed(seed: &mut u64) -> u64
    {
        *seed = seed
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_INCREMENT);
        return *seed >> LCG_SHIFT;
    }
}
