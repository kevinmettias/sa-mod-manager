//! Tests of importing an MO2, Bethesda or plain order list into a profile: ambiguity, disabled slots and separators.

use crate::workspace::external_order::{ExternalOrderFormat, ImportOrderOptions, import_profile_order};
use super::*;

#[test]
fn an_imported_list_entry_matching_several_mods_is_reported_not_guessed()
{
    // A list name with no exact id falls back to a substring match. When
    // that matches several mods, the importer silently took the first and
    // gave it the entry's position; it must report the ambiguity instead.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-order-ambiguous-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture state");
    let profile = ProfileJson {
        name: "amb".to_string(),
        mods: vec![
            export_entry("skygfx", ProfileModActivation::Enabled, 0),
            export_entry("skygfx_hd", ProfileModActivation::Enabled, 1),
            export_entry("other", ProfileModActivation::Enabled, SAMPLE_TWO),
        ],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write fixture profile");
    let list = root.join("order.txt");
    fs::write(&list, "sky\nother\n").fixture("write list");

    let imported = import_profile_order(
        &root,
        "amb",
        &list,
        ImportOrderOptions {
            format: ExternalOrderFormat::Plain,
            apply_activation: false,
            dry_run: true,
        },
    )
    .fixture("import list");

    assert_eq!(imported.matched, vec!["other".to_string()], "no mod is guessed for `sky`");
    assert!(
        imported.unmatched.iter().any(|name| name.starts_with("sky") && name.contains("ambiguous")),
        "the ambiguous entry is reported: {:?}",
        imported.unmatched
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn mo2_disabled_entries_keep_their_positions_in_the_order()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-order-mo2-slots-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture state");
    let profile = ProfileJson {
        name: "slots".to_string(),
        mods: vec![
            export_entry("low", ProfileModActivation::Enabled, 0),
            export_entry("middle", ProfileModActivation::Enabled, 1),
            export_entry("high", ProfileModActivation::Enabled, SAMPLE_TWO),
        ],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write fixture profile");
    let list = root.join("modlist.txt");
    fs::write(&list, "+high\n-middle\n+low\n").fixture("write list");
    let imported = import_profile_order(
        &root,
        "slots",
        &list,
        ImportOrderOptions {
            format: ExternalOrderFormat::Mo2,
            apply_activation: false,
            dry_run: false,
        },
    )
    .fixture("import list");
    assert_eq!(
        imported.matched,
        vec![
            "low".to_string(),
            "middle".to_string(),
            "high".to_string()
        ],
        "a disabled middle entry keeps its slot between low and high"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_entry_that_names_a_mod_exactly_keeps_it_from_a_looser_name()
{
    // `SkyGfx` exists only in MO2 but its name is contained in the
    // profile's `skygfx_hd`, which the list also names exactly further
    // down. The loose match took the mod's slot first, so skygfx_hd moved
    // to the top and beat a mod MO2 ranks above it.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-order-mo2-exact-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture state");
    let profile = ProfileJson {
        name: "exact".to_string(),
        mods: vec![
            export_entry("a", ProfileModActivation::Enabled, 0),
            export_entry("skygfx_hd", ProfileModActivation::Enabled, 1),
            export_entry("b", ProfileModActivation::Enabled, SAMPLE_TWO),
        ],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write fixture profile");
    let list = root.join("modlist.txt");
    fs::write(&list, "-SkyGfx\n+b\n+skygfx_hd\n+a\n").fixture("write list");

    let imported = import_profile_order(
        &root,
        "exact",
        &list,
        ImportOrderOptions {
            format: ExternalOrderFormat::Mo2,
            apply_activation: false,
            dry_run: true,
        },
    )
    .fixture("import list");

    assert_eq!(
        imported.matched,
        vec!["a".to_string(), "skygfx_hd".to_string(), "b".to_string()],
        "skygfx_hd keeps the slot its own entry gives it"
    );
    assert!(imported.unmatched.iter().any(|name| name.starts_with("SkyGfx")), "{:?}", imported.unmatched);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn mo2_separators_become_profile_separators_above_their_anchor()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-order-separators-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture state");
    let profile = ProfileJson {
        name: "groups".to_string(),
        mods: vec![
            export_entry("low", ProfileModActivation::Enabled, 0),
            export_entry("high", ProfileModActivation::Enabled, 1),
        ],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write fixture profile");
    let list = root.join("modlist.txt");
    fs::write(&list, "+high\n+Graphics_separator\n+low\n").fixture("write list");
    let imported = import_profile_order(
        &root,
        "groups",
        &list,
        ImportOrderOptions {
            format: ExternalOrderFormat::Mo2,
            apply_activation: false,
            dry_run: false,
        },
    )
    .fixture("import list");
    assert!(imported.unmatched.is_empty(), "{:?}", imported.unmatched);
    let separators = read_separators(&state_directory(&root), "groups");
    let [separator] = separators.as_slice() else {
        panic!("expected one separator, got {}", separators.len());
    };
    assert_eq!(separator.name, "Graphics");
    assert_eq!(
        separator.position, 1,
        "the divider sits above high in the ascending list"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_imported_separator_counts_the_disabled_mods_the_profile_shows()
{
    // A separator's position is a slot in the profile's whole list,
    // disabled mods included, but it was counted in the list of mods the
    // import reordered: a disabled mod above the anchor moved every
    // separator one row up, over the wrong mod.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-order-separator-slots-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture state");
    let profile = ProfileJson {
        name: "groups".to_string(),
        mods: vec![
            export_entry("off", ProfileModActivation::Disabled, 0),
            export_entry("low", ProfileModActivation::Enabled, 1),
            export_entry("high", ProfileModActivation::Enabled, SAMPLE_TWO),
        ],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write fixture profile");
    let list = root.join("modlist.txt");
    fs::write(&list, "+high\n+Graphics_separator\n+low\n").fixture("write list");

    import_profile_order(
        &root,
        "groups",
        &list,
        ImportOrderOptions {
            format: ExternalOrderFormat::Mo2,
            apply_activation: false,
            dry_run: false,
        },
    )
    .fixture("import list");

    let mut shown = load_profile_for_edit(&root, "groups").fixture("read profile").mods;
    shown.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let separators = read_separators(&state_directory(&root), "groups");
    let [separator] = separators.as_slice() else {
        panic!("expected one separator, got {}", separators.len());
    };
    assert_eq!(
        shown.get(separator.position).expect("a mod below the divider").id, "high",
        "the divider sits above high in the list the profile shows"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn bethesda_import_can_disable_an_unstarred_plugin()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-order-bethesda-{}-{}",
        std::process::id(),
        unix_now()
    ));
    ensure_state(&root).fixture("create fixture state");
    let profile = ProfileJson {
        name: "plugins".to_string(),
        mods: vec![
            export_entry("keeper", ProfileModActivation::Enabled, 0),
            export_entry("off", ProfileModActivation::Enabled, 1),
        ],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write fixture profile");
    let list = root.join("plugins.txt");
    fs::write(&list, "*keeper\noff\n").fixture("write list");
    let imported = import_profile_order(
        &root,
        "plugins",
        &list,
        ImportOrderOptions {
            format: ExternalOrderFormat::Bethesda,
            apply_activation: true,
            dry_run: false,
        },
    )
    .fixture("import list");
    assert_eq!(imported.activated, 0);
    assert_eq!(imported.deactivated, 1);
    let read = load_profile_for_edit(&root, "plugins").fixture("read profile");
    let off = read
        .mods
        .iter()
        .find(|entry| entry.id == "off")
        .fixture("off is present");
    assert!(
        !off.enabled,
        "an unprefixed plugins.txt line disables the plugin"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
