// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

pub struct ProfileModSelection<'a>
{
    pub profile_name: &'a str,
    pub mod_id: &'a str,
}

pub fn set_profile_mod_activation(
    game_root: &Path,
    selection: ProfileModSelection<'_>,
    activation: ProfileModActivation,
) -> Result<(), AppError>
{
    let profile_name = selection.profile_name;
    let mod_id = selection.mod_id;
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let Some(entry) = profile.mods.iter_mut().find(|entry| entry.id == mod_id) else {
        return Err(AppError::Usage(format!(
            "mod `{mod_id}` is not in profile `{profile_name}`"
        )));
    };
    entry.enabled = activation.is_enabled();
    normalize_profile_mod_entries(&mut profile.mods);
    write_profile_json(game_root, &profile)?;
    println!(
        "{} `{mod_id}` in profile `{profile_name}`",
        activation.label()
    );
    return Ok(());
}

pub fn set_profile_mod_order(
    game_root: &Path,
    selection: ProfileModSelection<'_>,
    order: i32,
) -> Result<(), AppError>
{
    let profile_name = selection.profile_name;
    let mod_id = selection.mod_id;
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let Some(entry) = profile.mods.iter_mut().find(|entry| entry.id == mod_id) else {
        return Err(AppError::Usage(format!(
            "mod `{mod_id}` is not in profile `{profile_name}`"
        )));
    };
    entry.load_order = order;
    normalize_profile_mod_entries(&mut profile.mods);
    write_profile_json(game_root, &profile)?;
    println!("set `{mod_id}` load_order to {order} in profile `{profile_name}`");
    return Ok(());
}

/// Persist an explicit load order for a profile from an ordered list of mod
/// ids (position 0 loads first). Positions are assigned contiguously, so the UI
/// can drag/reorder freely and store the whole result in one write.
///
/// The list may name only some of the profile's mods: the load-order solver
/// and the LOOT and external-list imports order enabled mods only. The listed
/// mods take, in the new order, the slots they occupy together now; every
/// unlisted mod keeps its exact slot. A disabled mod therefore stays where it
/// was among the others, and re-enabling it restores its old precedence. A
/// full list (the UI) is simply the new order.
pub fn set_profile_mod_order_list(
    game_root: &Path,
    profile_name: &str,
    ordered_ids: &[String],
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    // Current order, with duplicate ids removed.
    normalize_profile_mod_entries(&mut profile.mods);
    let present: BTreeSet<String> = profile.mods.iter().map(|entry| entry.id.clone()).collect();
    let mut listed_seen = BTreeSet::new();
    let listed: Vec<String> = ordered_ids
        .iter()
        .filter(|id| present.contains(id.as_str()) && listed_seen.insert(id.as_str()))
        .cloned()
        .collect();
    let listed_set: BTreeSet<&str> = listed.iter().map(String::as_str).collect();
    let mut next_listed = listed.iter();
    let final_order: Vec<String> = profile
        .mods
        .iter()
        .map(|entry| {
            if listed_set.contains(entry.id.as_str())
            {
                return next_listed.next().cloned().unwrap_or_else(|| entry.id.clone());
            }
            return entry.id.clone();
        })
        .collect();
    let position: BTreeMap<String, usize> = final_order
        .into_iter()
        .enumerate()
        .map(|(idx, id)| (id, idx))
        .collect();
    for entry in &mut profile.mods
    {
        if let Some(slot) = position.get(&entry.id)
        {
            entry.load_order = *slot as i32;
        }
    }
    normalize_profile_mod_entries(&mut profile.mods);
    write_profile_json(game_root, &profile)?;
    log_info!("updated load order for profile `{profile_name}`");
    return Ok(());
}

/// Enable or disable every mod in a profile at once. With `Disabled` this is the
/// "all mods off" / vanilla mode: the profile stays intact but materializes
/// nothing, so the next run is vanilla.
pub fn set_all_profile_mods(
    game_root: &Path,
    profile_name: &str,
    activation: ProfileModActivation,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let enabled = activation.is_enabled();
    for entry in &mut profile.mods
    {
        entry.enabled = enabled;
    }
    normalize_profile_mod_entries(&mut profile.mods);
    let count = profile.mods.len();
    write_profile_json(game_root, &profile)?;
    println!(
        "{} all {count} mods in profile `{profile_name}`",
        activation.label()
    );
    return Ok(());
}

/// Have just these mods of the profile on, and the others off: what was switched all at
/// once can be put back so. A name that the profile does not have is passed over.
pub fn set_profile_mods_on(game_root: &Path, profile_name: &str, on: &[String]) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    for entry in &mut profile.mods
    {
        entry.enabled = on.contains(&entry.id);
    }
    normalize_profile_mod_entries(&mut profile.mods);
    write_profile_json(game_root, &profile)?;
    let count = profile.mods.iter().filter(|entry| return entry.enabled).count();
    println!("{count} of {} mods are on in profile `{profile_name}`", profile.mods.len());
    return Ok(());
}

pub fn remove_mod_from_profile_json(
    game_root: &Path,
    selection: ProfileModSelection<'_>,
) -> Result<(), AppError>
{
    let profile_name = selection.profile_name;
    let mod_id = selection.mod_id;
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let removed_slots = super::separators::shown_slots(&profile.mods, |entry| entry.id == mod_id);
    profile.mods.retain(|entry| entry.id != mod_id);
    if removed_slots.is_empty()
    {
        return Err(AppError::Usage(format!(
            "mod `{mod_id}` is not in profile `{profile_name}`"
        )));
    }
    try_forget_profile_mod_references(&mut profile, mod_id);
    normalize_profile_mod_entries(&mut profile.mods);
    write_profile_json(game_root, &profile)?;
    super::separators::shift_separators_after_removal(
        &state_directory(game_root),
        profile_name,
        &removed_slots,
    )?;
    println!("removed `{mod_id}` from profile `{profile_name}`");
    return Ok(());
}

/// Drop what a profile keeps about a mod that has left it: ordering rules
/// naming its id, the destinations it was set to win and the external-tool
/// steps it was chosen for. A disabled mod keeps these, waiting for it; once
/// the mod is gone, a rule naming its id fell back to matching any mod whose
/// name contains the id, and a mod added later under the id inherited choices
/// made about this one. Returns whether anything was dropped.
pub(crate) fn try_forget_profile_mod_references(profile: &mut ProfileJson, mod_id: &str) -> bool
{
    let token = crate::workspace::load_order::normalize_match_text(mod_id);
    let names_mod = |side: &str| crate::workspace::load_order::normalize_match_text(side) == token;
    let rule_count = profile.load_order_rules.len();
    profile
        .load_order_rules
        .retain(|rule| !names_mod(&rule.before) && !names_mod(&rule.after));
    let mut forgot = profile.load_order_rules.len() != rule_count;
    for field in [PROFILE_WINNERS_FIELD, PROFILE_STEP_CHOICES_FIELD]
    {
        forgot |= try_forget_choices_of_mod(&mut profile.extra, field, mod_id);
    }
    return forgot;
}

/// The profile fields that map a destination or step to the mod chosen for it.
const PROFILE_WINNERS_FIELD: &str = "winners";
const PROFILE_STEP_CHOICES_FIELD: &str = "step_choices";

/// Remove the entries of a `target -> mod id` profile field that choose
/// `mod_id`; a field left empty is removed, as clearing its last choice does.
fn try_forget_choices_of_mod(
    extra: &mut BTreeMap<String, serde_json::Value>,
    field: &str,
    mod_id: &str,
) -> bool
{
    let Some(choices) = extra.get_mut(field).and_then(serde_json::Value::as_object_mut) else {
        return false;
    };
    let count = choices.len();
    choices.retain(|_, chosen| {
        return !chosen
            .as_str()
            .is_some_and(|chosen| chosen.trim().eq_ignore_ascii_case(mod_id));
    });
    let forgot = choices.len() != count;
    if forgot && choices.is_empty()
    {
        extra.remove(field);
    }
    return forgot;
}

fn normalize_profile_mod_entries(mods: &mut Vec<ProfileModEntry>)
{
    let mut seen = BTreeSet::new();
    mods.retain(|entry| seen.insert(entry.id.clone()));
    mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture load orders: the membership list under judgment is what these name.
    const LATE_ORDER: i32 = 300;
    const MIDDLE_ORDER: i32 = 200;
    const EARLY_ORDER: i32 = 100;
    const FIRST_ORDER: i32 = 50;
    const SAMPLE_ORDER_COUNT: i32 = 2;

    #[test]
    fn normalize_profile_mod_entries_removes_duplicate_ids_and_sorts()
    {
        let mut entries = vec![
            test_entry("late", LATE_ORDER),
            test_entry("dup", MIDDLE_ORDER),
            test_entry("dup", EARLY_ORDER),
            test_entry("early", FIRST_ORDER),
        ];

        normalize_profile_mod_entries(&mut entries);

        let ids = entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(ids, vec!["early", "dup", "late"]);
        let orders = entries
            .iter()
            .map(|entry| entry.load_order)
            .collect::<Vec<_>>();
        assert_eq!(orders, vec![FIRST_ORDER, MIDDLE_ORDER, LATE_ORDER]);
    }

    #[test]
    fn set_all_profile_mods_toggles_every_entry()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-allmods-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&game_root)
            .expect("the test fixture is created before this assertion reads it");
        let profile = ProfileJson {
            name: "vanilla".to_string(),
            mods: vec![test_entry("a", EARLY_ORDER), test_entry("b", MIDDLE_ORDER)],
            ..Default::default()
        };
        write_profile_json(&game_root, &profile)
            .expect("the test fixture is created before this assertion reads it");

        // All off → every mod disabled (vanilla), then all on → every mod enabled.
        set_all_profile_mods(&game_root, "vanilla", ProfileModActivation::Disabled)
            .expect("the test fixture is created before this assertion reads it");
        let read = load_profile_for_edit(&game_root, "vanilla")
            .expect("the test fixture is created before this assertion reads it");
        assert!(read.mods.iter().all(|entry| !entry.enabled));

        set_all_profile_mods(&game_root, "vanilla", ProfileModActivation::Enabled)
            .expect("the test fixture is created before this assertion reads it");
        let read = load_profile_for_edit(&game_root, "vanilla")
            .expect("the test fixture is created before this assertion reads it");
        assert!(read.mods.iter().all(|entry| entry.enabled));

        // What was on before comes back, and a mod that is gone is no reason to stop.
        set_profile_mods_on(&game_root, "vanilla", &["b".to_string(), "gone".to_string()])
            .expect("the test fixture is created before this assertion reads it");
        let read = load_profile_for_edit(&game_root, "vanilla")
            .expect("the test fixture is created before this assertion reads it");
        let on: Vec<&str> = read.mods.iter().filter(|entry| entry.enabled).map(|entry| entry.id.as_str()).collect();
        assert_eq!(on, ["b"]);
        fs::remove_dir_all(&game_root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn set_profile_mod_order_list_applies_explicit_sequence()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-orderlist-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&game_root)
            .expect("the test fixture is created before this assertion reads it");
        // Start with a deliberately scrambled load order.
        let profile = ProfileJson {
            name: "load".to_string(),
            mods: vec![
                test_entry("alpha", LATE_ORDER),
                test_entry("bravo", EARLY_ORDER),
                test_entry("charlie", MIDDLE_ORDER),
            ],
            ..Default::default()
        };
        write_profile_json(&game_root, &profile)
            .expect("the test fixture is created before this assertion reads it");

        // Ask for an explicit top-to-bottom order and confirm it round-trips.
        let desired = vec![
            "charlie".to_string(),
            "alpha".to_string(),
            "bravo".to_string(),
        ];
        set_profile_mod_order_list(&game_root, "load", &desired)
            .expect("the test fixture is created before this assertion reads it");

        let read = load_profile_for_edit(&game_root, "load")
            .expect("the test fixture is created before this assertion reads it");
        let ids = read
            .mods
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(ids, vec!["charlie", "alpha", "bravo"]);
        // Positions are contiguous so later drags/edits start from a clean slate.
        let orders = read
            .mods
            .iter()
            .map(|entry| entry.load_order)
            .collect::<Vec<_>>();
        assert_eq!(orders, vec![0, 1, SAMPLE_ORDER_COUNT]);
        fs::remove_dir_all(&game_root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_mod_removed_from_a_profile_takes_its_rules_and_choices_with_it()
    {
        // The user's rule put `fix` after `base`. With `fix` gone the rule
        // matched by substring instead and moved `fix_hd`, and the winner and
        // step choice naming `fix` waited for any later mod given that id.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-remove-references-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&game_root)
            .expect("the test fixture is created before this assertion reads it");
        let mut profile = ProfileJson {
            name: "refs".to_string(),
            mods: vec![
                test_entry("fix_hd", FIRST_ORDER),
                test_entry("base", EARLY_ORDER),
                test_entry("fix", MIDDLE_ORDER),
            ],
            load_order_rules: vec![
                ProfileOrderRule {
                    before: "base".to_string(),
                    after: "Fix".to_string(),
                    ..Default::default()
                },
                ProfileOrderRule {
                    before: "other".to_string(),
                    after: "base".to_string(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        profile.extra.insert(
            "winners".to_string(),
            serde_json::json!({"data/handling.cfg": "fix"}),
        );
        profile.extra.insert(
            "step_choices".to_string(),
            serde_json::json!({"a.img::x.dff": "fix", "b.img::y.dff": "base"}),
        );
        write_profile_json(&game_root, &profile)
            .expect("the test fixture is created before this assertion reads it");
        remove_mod_from_profile_json(
            &game_root,
            ProfileModSelection {
                profile_name: "refs",
                mod_id: "fix",
            },
        )
        .expect("remove fix from the profile");
        let read = load_profile_for_edit(&game_root, "refs")
            .expect("the test fixture is created before this assertion reads it");
        let rules: Vec<(&str, &str)> = read
            .load_order_rules
            .iter()
            .map(|rule| (rule.before.as_str(), rule.after.as_str()))
            .collect();
        assert_eq!(rules, vec![("other", "base")], "rules about other mods stay");
        assert!(!read.extra.contains_key("winners"), "{:?}", read.extra);
        assert_eq!(
            read.extra.get("step_choices"),
            Some(&serde_json::json!({"b.img::y.dff": "base"}))
        );
        let order = crate::workspace::plan_load_order(&game_root, "refs")
            .expect("the test fixture is created before this assertion reads it");
        let ids: Vec<&str> = order.order.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["fix_hd", "base"], "no rule names fix_hd");
        fs::remove_dir_all(&game_root)
            .expect("the test fixture is created before this assertion reads it");
    }

    fn test_entry(id: &str, load_order: i32) -> ProfileModEntry
    {
        return ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order,
            config: PathBuf::from(format!("{id}.json")),
            ..Default::default()
        };
    }
}
