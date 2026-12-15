// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the overwrite state under judgment is what these name.
#[cfg(test)]
const FIRST_LOAD_ORDER: i32 = 100;
#[cfg(test)]
const SECOND_LOAD_ORDER: i32 = 200;

/// MO2-style per-mod overwrite state, computed from the effective conflict
/// report (profile winner overrides and protected/documentation exclusions
/// included), not from the raw last-provider order.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ModOverwriteState
{
    pub(crate) wins: usize,
    pub(crate) losses: usize,
    pub(crate) undecided: usize,
    pub(crate) provided: usize,
    pub(crate) overwrites_others: bool,
    pub(crate) overwritten: bool,
    /// Every copyable target this mod provides is won by another mod.
    pub(crate) full: bool,
    /// Some but not all provided targets are lost.
    pub(crate) partial: bool,
    pub(crate) both: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) win_examples: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) loss_examples: Vec<String>,
}

const MAX_EXAMPLES: usize = 10;

pub(crate) fn collect_overwrite_states(
    game_root: &Path,
    profile_name: &str,
) -> Result<BTreeMap<String, ModOverwriteState>, AppError>
{
    let report = collect_profile_conflict_report(game_root, profile_name)?;
    let mut states: BTreeMap<String, ModOverwriteState> = BTreeMap::new();
    let mut provided: BTreeMap<String, usize> = BTreeMap::new();
    for conflict in &report.conflicts
    {
        if conflict.protected.is_some() || conflict.documentation
        {
            continue;
        }
        for provider in &conflict.providers
        {
            let count = provided.entry(provider.clone()).or_insert(0);
            *count = count.saturating_add(1);
        }
        let winner = conflict.winner.trim();
        if winner.is_empty()
        {
            for provider in &conflict.providers
            {
                let state = states.entry(provider.clone()).or_default();
                state.undecided = state.undecided.saturating_add(1);
            }
            continue;
        }
        for provider in &conflict.providers
        {
            let state = states.entry(provider.clone()).or_default();
            if provider.as_str() == winner
            {
                state.wins = state.wins.saturating_add(1);
                push_example(&mut state.win_examples, &conflict.target);
            }
            else
            {
                state.losses = state.losses.saturating_add(1);
                push_example(&mut state.loss_examples, &conflict.target);
            }
        }
    }
    for (id, count) in provided
    {
        states.entry(id).or_default().provided = count;
    }
    for shadowed in &report.shadowed
    {
        if let Some(state) = states.get_mut(&shadowed.mod_id)
        {
            state.full = true;
            state.provided = state.provided.max(shadowed.provided);
        }
    }
    for state in states.values_mut()
    {
        state.overwrites_others = state.wins > 0;
        state.overwritten = state.losses > 0;
        state.partial = state.overwritten && !state.full;
        state.both = state.overwrites_others && state.overwritten;
    }
    return Ok(states);
}

/// Record one example target, keeping the list bounded.
fn push_example(examples: &mut Vec<String>, target: &str)
{
    if examples.len() < MAX_EXAMPLES
    {
        examples.push(target.to_string());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    #[test]
    fn later_mod_wins_and_the_other_is_fully_overridden()
    {
        let root = fixture();
        let states = collect_overwrite_states(&root, "p").fixture("states");
        let a = states.get("a").fixture("a");
        let b = states.get("b").fixture("b");
        assert_eq!(a.losses, 1);
        assert!(a.overwritten);
        assert!(a.full);
        assert!(!a.overwrites_others);
        assert_eq!(b.wins, 1);
        assert!(b.overwrites_others);
        assert!(!b.overwritten);
        assert!(!b.both);
        assert!(b.win_examples.iter().any(|target| target.contains("shared.dat")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-overwrite-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        fs::create_dir_all(&root).fixture("create root");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let mut entries = Vec::new();
        for (id, load_order) in [("a", FIRST_LOAD_ORDER), ("b", SECOND_LOAD_ORDER)]
        {
            let source = state_directory(&root)
                .join("library")
                .join(id)
                .join("source");
            fs::create_dir_all(source.join("payload")).fixture("create source");
            fs::write(source.join("payload").join("shared.dat"), id.as_bytes())
                .fixture("write source");
            let config_path = state_directory(&root)
                .join("mods")
                .join(id)
                .join("mod.json");
            fs::create_dir_all(config_path.parent().fixture("config parent"))
                .fixture("create config dir");
            fs::write(
                &config_path,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"data","kind":"modloader","enabled":true,"optional":false}}]}}"#,
                    source.display().to_string().replace('\\', "\\\\")
                ),
            )
            .fixture("write config");
            entries.push(ProfileModEntry {
                id: id.to_string(),
                enabled: true,
                load_order,
                config: config_path,
                root_overrides: BTreeMap::new(),
            });
        }
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods = entries;
        write_profile_json(&root, &profile).fixture("write profile");
        return root;
    }
}
