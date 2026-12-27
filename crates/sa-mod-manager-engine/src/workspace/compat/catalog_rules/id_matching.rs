//! Matches a rule's mod-id tokens against a profile's enabled mods.

use super::BTreeSet;

/// Whether a rule applies to the enabled `ids`. Each `when` token names a
/// different mod (one mod matching two tokens is one mod, not the pair the
/// rule is about), and `unless` asks about another mod: the mods the rule is
/// about cannot satisfy it themselves, as `proper_fixes_for_rosa_evolved`
/// would satisfy `unless: rosa_evolved`. The rule applies when some
/// assignment of distinct mods to its `when` tokens leaves no other mod
/// matching an `unless` token.
pub(in crate::workspace::compat) fn is_rule_match(rule: &super::super::super::rules::CompatRule, ids: &BTreeSet<String>) -> bool
{
    if rule.when.is_empty()
    {
        return false;
    }
    let ids: Vec<&String> = ids.iter().collect();
    let unless_satisfied_by_another = |assigned: &[usize]| {
        return rule.unless.iter().any(|token| {
            ids.iter()
                .enumerate()
                .any(|(index, id)| !assigned.contains(&index) && is_id_match(id, token))
        });
    };
    return has_distinct_assignment(&rule.when, &ids, &mut Vec::new(), &|assigned| {
        !unless_satisfied_by_another(assigned)
    });
}

/// The one mod-id token matcher for catalog rules and a mod's own
/// `requires`/`conflicts`. A bare token is a family match (`rosa_evolved`
/// finds `rosa_evolved_june`); `=name` is one exact id, needed when one mod id
/// contains another (`proper_fixes` inside `proper_fixes_for_rosa_evolved`).
pub(crate) fn is_id_match(id: &str, token: &str) -> bool
{
    let token = token.trim();
    if let Some(exact) = token.strip_prefix('=')
    {
        return id.eq_ignore_ascii_case(exact.trim());
    }
    return id.to_ascii_lowercase().contains(&token.to_ascii_lowercase());
}

/// Whether distinct entries of `ids` can be assigned to every token (in
/// order) such that `accept` holds for the assignment. Rules have a couple of
/// tokens, so a small backtracking search suffices.
pub(in crate::workspace::compat) fn has_distinct_assignment(
    tokens: &[String],
    ids: &[&String],
    assigned: &mut Vec<usize>,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    accept: &dyn Fn(&[usize]) -> bool,
) -> bool
{
    let Some((token, rest)) = tokens.split_first() else {
        return accept(assigned);
    };
    for (index, id) in ids.iter().enumerate()
    {
        if assigned.contains(&index) || !is_id_match(id, token)
        {
            continue;
        }
        assigned.push(index);
        let found = has_distinct_assignment(rest, ids, assigned, accept);
        assigned.pop();
        if found
        {
            return true;
        }
    }
    return false;
}
