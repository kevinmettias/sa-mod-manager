//! Manual payloads a copied folder still leaves to do: `.oiv` packages and unlisted add-on packs.

use super::*;

#[test]
fn an_openiv_package_in_a_copied_folder_stays_a_manual_step()
{
    // A folder the plan copies covered every manual step inside it, so
    // an `.oiv` shipped beside the mod's `.asi` was dropped from the mod's
    // steps: mod info, preflight and the completion gate never asked for
    // the OpenIV install, which a loose copy does not perform.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-oiv-step-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create game");
    fs::write(game_root.join("GTA5.exe"), b"exe").fixture("write exe");
    let package = root.join("ModName");
    fs::create_dir_all(package.join("ModName")).fixture("create package");
    fs::write(package.join("ModName").join("ModName.asi"), b"asi").fixture("write asi");
    fs::write(package.join("ModName").join("ModName.oiv"), b"oiv").fixture("write oiv");
    let report = analyze_package(&package, &game_root).fixture("analyze");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    assert!(
        report.manual_payloads.iter().any(|payload| payload.path.ends_with(".oiv")),
        "the analysis records the OpenIV step: {:?}",
        report.manual_payloads
    );

    let steps = manual_payloads_not_planned(&report, &plan);

    assert!(
        steps.iter().any(|payload| payload.path.ends_with("ModName.oiv")),
        "the OpenIV package is still a step: {:?} with operations {:?}",
        steps,
        plan.operations.iter().map(|operation| &operation.source_root).collect::<Vec<_>>()
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_copied_add_on_pack_still_needs_listing_in_the_dlc_list()
{
    // GTA V loads an add-on pack only once dlclist.xml, inside update.rpf,
    // lists it. A readme copy step put the pack's dlc.rpf in the dlcpacks
    // folder, the copy covered the pack's manual step, and the listing the
    // same readme line asked for was dropped: mod info, preflight and the
    // completion gate never asked for it, and the car never loaded.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-addon-pack-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("create game");
    fs::write(game_root.join("GTA5.exe"), b"exe").fixture("write exe");
    let package = root.join("AddonCar");
    fs::create_dir_all(package.join("AddonCar")).fixture("create package");
    fs::write(package.join("AddonCar").join("dlc.rpf"), b"RPF7").fixture("write pack");
    fs::write(
        package.join("AddonCar").join("readme.txt"),
        "Install: copy the dlc.rpf to mods/update/x64/dlcpacks/addoncar/ and add <Item>dlcpacks:/addoncar/</Item> to dlclist.xml\n",
    )
    .fixture("write readme");
    let report = analyze_package(&package, &game_root).fixture("analyze");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let copied = plan.operations.iter().any(|operation| operation.source_root.ends_with("dlc.rpf"));
    let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
    assert!(copied, "the readme copy is planned: {sources:?}");

    let steps = manual_payloads_not_planned(&report, &plan);
    assert!(
        steps
            .iter()
            .any(|payload| payload.path.ends_with("dlc.rpf") && payload.reason.contains("dlclist.xml")),
        "listing the pack is still a step: {steps:?}"
    );

    // A pack of a name the install already ships replaces an official
    // pack, which dlclist.xml lists already.
    fs::create_dir_all(game_root.join("update").join("x64").join("dlcpacks").join("addoncar"))
        .fixture("create official pack");
    let steps = manual_payloads_not_planned(&report, &plan);
    assert!(steps.is_empty(), "an official pack needs no listing: {steps:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
