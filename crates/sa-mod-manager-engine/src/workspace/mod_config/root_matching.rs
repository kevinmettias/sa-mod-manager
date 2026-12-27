//! Which previous install root a fresh one matches: source keys, planner snapshots, a root split into parts or moved under a renamed wrapper folder, and root identity.

use super::{BTreeMap, BTreeSet, is_same_game_path, normalize_path};

pub(super) fn root_map(
    roots: Option<&serde_json::Value>,
) -> BTreeMap<String, &serde_json::Value>
{
    return roots
        .and_then(serde_json::Value::as_array)
        .map(|roots| {
            roots
                .iter()
                .filter_map(|root| {
                    root.get("source")
                        .and_then(serde_json::Value::as_str)
                        .map(|source| (root_source_key(source), root))
                })
                .collect()
        })
        .unwrap_or_default();
}

/// The previous root each source's fresh root merges with. One source can
/// carry several roots (a user-added root deploying a folder the planner also
/// deploys elsewhere); the planner's is the one matching its snapshot, else
/// the first, since a config lists the planner's roots before added ones.
pub(super) fn planner_root_per_source(
    old_roots: &[&serde_json::Value],
    snapshot: &BTreeMap<String, &serde_json::Value>,
) -> BTreeMap<String, usize>
{
    let mut chosen: BTreeMap<String, usize> = BTreeMap::new();
    // The planner's root exactly as it generated it.
    for (index, root) in old_roots.iter().enumerate()
    {
        let Some(source) = root.get("source").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let key = root_source_key(source);
        if snapshot.get(&key).is_some_and(|generated| is_same_install_root(generated, root))
        {
            chosen.entry(key).or_insert(index);
        }
    }
    // Otherwise, as hand-edited, the first root of its source.
    for (index, root) in old_roots.iter().enumerate()
    {
        if let Some(source) = root.get("source").and_then(serde_json::Value::as_str)
        {
            chosen.entry(root_source_key(source)).or_insert(index);
        }
    }
    return chosen;
}

/// Where to look for the previous root a fresh root is a part of.
#[derive(Clone, Copy)]
pub(super) struct SplitRootLookup<'a>
{
    pub(super) old_roots: &'a [&'a serde_json::Value],
    pub(super) snapshot: &'a BTreeMap<String, &'a serde_json::Value>,
    pub(super) planner_roots: &'a BTreeMap<String, usize>,
    pub(super) fresh_sources: &'a BTreeSet<String>,
    /// The fresh root's source key.
    pub(super) part: &'a str,
}

/// The nearest previous planner root that encloses a fresh root's source and
/// that the fresh plan no longer has: the fresh root is one of its parts.
pub(super) fn enclosing_split_root<'a>(lookup: SplitRootLookup<'a>) -> Option<&'a serde_json::Value>
{
    let whole_package = |key: &str| key.is_empty() || key == ".";
    return lookup
        .planner_roots
        .iter()
        .filter(|(key, _)| {
            let encloses = whole_package(key) || lookup.part.starts_with(&format!("{key}/"));
            return encloses
                && !whole_package(lookup.part)
                && lookup.snapshot.contains_key(*key)
                && !lookup.fresh_sources.contains(*key);
        })
        .max_by_key(|(key, _)| if whole_package(key) { 0 } else { key.len() })
        .and_then(|(_, &index)| lookup.old_roots.get(index).copied());
}

/// The previous planner root a fresh one replaces when an update renamed the
/// package's wrapper folder (`Wrapped v1/scripts` is now `Wrapped v2/scripts`):
/// the same path below a first folder the fresh plan no longer has, matched
/// by exactly one previous root.
pub(super) fn renamed_wrapper_root(lookup: SplitRootLookup<'_>) -> Option<&serde_json::Value>
{
    let (wrapper, rest) = lookup.part.split_once('/')?;
    let mut previous = lookup.planner_roots.iter().filter(|(key, _)| {
        let Some((old_wrapper, old_rest)) = key.split_once('/') else {
            return false;
        };
        let wrapper_prefix = format!("{old_wrapper}/");
        let wrapper_gone = !lookup.fresh_sources.iter().any(|fresh| fresh.starts_with(&wrapper_prefix));
        return old_wrapper != wrapper
            && old_rest == rest
            && wrapper_gone
            && lookup.snapshot.contains_key(*key);
    });
    let (_, &index) = previous.next()?;
    if previous.next().is_some()
    {
        return None;
    }
    return lookup.old_roots.get(index).copied();
}

/// Whether a previous root is the planner's: one it generated as written, or
/// the root its source's fresh root would merge with (a hand-edited planner
/// root whose source the planner no longer deploys).
pub(super) fn is_planner_root(
    root: &serde_json::Value,
    index: usize,
    snapshot: &[serde_json::Value],
    planner_roots: &BTreeMap<String, usize>,
) -> bool
{
    if snapshot.iter().any(|generated| is_same_install_root(generated, root))
    {
        return true;
    }
    let source = root_text(root, "source");
    let generated_source = snapshot
        .iter()
        .any(|generated| {
            let generated_source = root_text(generated, "source");
            is_same_game_path(generated_source, source)
        });
    return generated_source && planner_roots.get(&root_source_key(source)) == Some(&index);
}

/// A root source's identity: the folder it names on the game's file system,
/// whatever its case or slashes (as [`is_same_game_path`] compares).
pub(super) fn root_source_key(source: &str) -> String
{
    return normalize_path(source).to_ascii_lowercase();
}

/// Two roots deploy the same thing: one source to one target as one kind.
pub(super) fn is_same_install_root(left: &serde_json::Value, right: &serde_json::Value) -> bool
{
    return ["source", "target", "kind"]
        .iter()
        .all(|field| left.get(*field) == right.get(*field));
}

pub(super) fn root_text<'a>(root: &'a serde_json::Value, field: &str) -> &'a str
{
    return root.get(field).and_then(serde_json::Value::as_str).unwrap_or("");
}
