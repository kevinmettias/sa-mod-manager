//! Tests that the folders and game paths a readme names become the install destination.


#[test]
fn a_cumulative_install_line_keeps_a_named_data_folder_beside_the_file()
{
    // Menyoo's readme names a file and a data folder in one cumulative
    // sentence. Both belong in the game folder; the folder keeps its name,
    // and neither name is quoted, so source inference alone drops one.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-cumulative-sources-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
    let source = root.join("MenyooSP");
    std::fs::create_dir_all(source.join("menyooStuff")).expect("create fixture");
    std::fs::write(source.join("Menyoo.asi"), b"asi").expect("write fixture");
    std::fs::write(source.join("menyooStuff").join("data.xml"), b"<xml/>")
        .expect("write fixture");
    std::fs::write(
        source.join("Readme.txt"),
        "How to install:\nPlace Menyoo.asi and menyooStuff (and any other important-looking files) in the GTA V directory.\n",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    let targets: Vec<(&str, &std::path::Path)> = plan
        .operations
        .iter()
        .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
        .collect();
    assert!(
        targets.contains(&("Menyoo.asi", game.as_path())),
        "the ASI goes to the game root: {targets:?}"
    );
    assert!(
        targets.contains(&("menyooStuff", game.join("menyooStuff").as_path())),
        "the data folder keeps its name under the game root: {targets:?}"
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_new_folder_called_name_is_part_of_the_destination()
{
    // "create a new folder called \"enzo02\"" names the folder the payload
    // belongs in; copying the folder's contents straight into dlcpacks
    // would put dlc.rpf where the game never looks for it.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-called-folder-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
    let source = root.join("Enzo");
    std::fs::create_dir_all(source.join("enzo02")).expect("create fixture");
    std::fs::write(source.join("enzo02").join("dlc.rpf"), b"dlc").expect("write fixture");
    std::fs::write(
        source.join("readme.txt"),
        "Installation:
1.- Go to \"/update/x64/dlcpacks/\", create a new folder called \"enzo02\" and put inside the \"dlc.rpf\" file.
",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    let copy = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("go to"))
        .expect("the copy step is parsed");
    assert_eq!(copy.source.as_deref(), Some("enzo02"));
    assert_eq!(copy.target.as_deref(), Some("update/x64/dlcpacks/enzo02"));
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    assert!(
        plan.operations.iter().any(|operation| operation.source_root == "enzo02"
            && operation.target_root == game.join("update/x64/dlcpacks/enzo02")),
        "the payload keeps its named folder: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_arrow_separated_game_path_keeps_the_named_folder()
{
    // Readmes write game paths with ">" and put the word "folder" before
    // the quoted name. Both must read as one literal destination, and a
    // later path that goes inside update.rpf stays an archive step.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-arrow-path-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
    let source = root.join("mvisiongt");
    std::fs::create_dir_all(source.join("mvisiongt").join("Add-On")).expect("create fixture");
    std::fs::write(
        source.join("mvisiongt").join("Add-On").join("dlc.rpf"),
        b"dlc",
    )
    .expect("write fixture");
    std::fs::write(
        source.join("mvisiongt").join("Installation.txt"),
        "Installation:

STEP 1

ADD a new folder \"mvisiongt\" to GTA V > mods > update > x64 > dlcpacks and drop the dlc.rpf located in
the download into the folder.

STEP 2

ADD  -    <item>dlcpacks:\\mvisiongt\\</item>
to the end of the dlc list located GTA V > mods > update > update.rpf > common > data

Copy the new dlclist.xml to GTA V > mods > update > update.rpf > common > data
",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    let copy = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("add a new folder"))
        .expect("the step is parsed");
    assert_eq!(copy.source.as_deref(), Some("mvisiongt"));
    assert_eq!(
        copy.target.as_deref(),
        Some("mods/update/x64/dlcpacks/mvisiongt")
    );
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    assert!(
        plan.operations.iter().any(|operation| operation.source_root == "mvisiongt"
            && operation.target_root == game.join("mods/update/x64/dlcpacks/mvisiongt")),
        "the DLC folder lands inside the mods tree: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    let dlc_list = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("dlclist"))
        .expect("the dlc-list copy step is recorded");
    assert!(
        dlc_list.source.is_none() && dlc_list.target.is_none(),
        "a destination inside update.rpf is never a loose copy: {}",
        dlc_list.source.as_deref().unwrap_or("none")
    );
    assert!(
        dlc_list
            .confidence_reasons
            .iter()
            .any(|reason| reason.contains("mods/update/update.rpf")),
        "the review names the archive: {:?}",
        dlc_list.confidence_reasons
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn deletion_guidance_does_not_become_a_copy_destination()
{
    // "delete all original folders in "Myths Maker/CLEO/Myths" and install
    // only these" is guidance about an installed tree; the same sentence
    // must not replace the ModLoader install with a CLEO copy.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-deletion-guidance-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("mythspack");
    std::fs::create_dir_all(source.join("Myths Maker").join("CLEO").join("Animals"))
        .expect("create fixture");
    std::fs::write(
        source.join("Myths Maker").join("CLEO").join("Animals").join("deer.cs"),
        b"script",
    )
    .expect("write fixture");
    std::fs::write(
        source.join("Readme.txt"),
        "Extract the folder \"Myths Maker\" to your Modloader folder.
You can delete all original folders in \"Myths Maker/CLEO/Myths\" and install only these.
",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    let guidance = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("delete"))
        .expect("the deletion sentence is recorded");
    assert!(
        guidance.confidence < crate::settings::readme_auto_confidence(),
        "deletion guidance stays out of the auto plan: {}",
        guidance.confidence
    );
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    let loader = game
        .join("modloader")
        .join(crate::settings::modloader_folder_name(&plan.package_id));
    assert!(
        plan.operations.iter().any(|operation| operation.source_root == "Myths Maker"
            && operation.target_root == loader),
        "the author's ModLoader root stands: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_folder_named_without_its_space_still_resolves()
{
    // "Extract the folder "WheelDetach" to your Modloader folder." names a
    // package folder written "Wheel Detach"; the compact forms match.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-compact-name-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("wheelpack");
    std::fs::create_dir_all(source.join("Wheel Detach")).expect("create fixture");
    std::fs::write(
        source.join("Wheel Detach").join("WheelDetach.SA.asi"),
        b"asi",
    )
    .expect("write fixture");
    std::fs::write(source.join("Wheel Detach").join("WheelDetach.ini"), b"ini")
        .expect("write fixture");
    std::fs::write(
        source.join("Readme.txt"),
        "Extract the folder \"WheelDetach\" to your Modloader folder.
",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    let copy = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.to_ascii_lowercase().contains("wheeldetach"))
        .expect("the folder sentence is parsed");
    assert_eq!(copy.source.as_deref(), Some("Wheel Detach"));
    assert_eq!(copy.target.as_deref(), Some("modloader"));
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    let loader = game
        .join("modloader")
        .join(crate::settings::modloader_folder_name(&plan.package_id));
    assert!(
        plan.operations.iter().any(|operation| operation.source_root == "Wheel Detach"
            && operation.target_root == loader),
        "the named folder installs into the loader tree: {:?}",
        plan.operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_folder_the_readme_says_to_create_is_part_of_the_destination()
{
    // "create a folder called mycar in mods/update/x64/dlcpacks and put
    // dlc.rpf there": the created folder was not part of the destination
    // unless it was the package's own folder name, so dlc.rpf was copied
    // straight into dlcpacks/, where the game never loads it and the next
    // add-on of the same shape overwrites it.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-created-folder-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
    let source = root.join("Car");
    std::fs::create_dir_all(&source).expect("create fixture");
    std::fs::write(source.join("dlc.rpf"), b"dlc").expect("write fixture");
    std::fs::write(
        source.join("readme.txt"),
        "Install: create a folder called mycar in mods/update/x64/dlcpacks and put dlc.rpf there.\n",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    let targets: Vec<_> = plan
        .operations
        .iter()
        .map(|operation| (&operation.source_root, &operation.target_root))
        .collect();
    assert!(
        plan.operations
            .iter()
            .any(|operation| operation.target_root == game.join("mods/update/x64/dlcpacks/mycar")),
        "dlc.rpf goes into the folder the readme creates: {targets:?}"
    );
    assert!(
        !plan.operations
            .iter()
            .any(|operation| operation.target_root == game.join("mods/update/x64/dlcpacks")),
        "nothing lands loose in dlcpacks/: {targets:?}"
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_readme_naming_the_scripts_folder_installs_there()
{
    // A GTA V .NET script ships as a bare MyScript.dll whose readme says
    // "put MyScript.dll and MyScript.ini in your scripts folder". The
    // scripts folder was no destination the parser knew, so the step had
    // no target and the script installed nothing.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-scripts-folder-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
    let source = root.join("MyScript");
    std::fs::create_dir_all(&source).expect("create fixture");
    std::fs::write(source.join("MyScript.dll"), b"dll").expect("write fixture");
    std::fs::write(source.join("MyScript.ini"), b"[a]").expect("write fixture");
    std::fs::write(
        source.join("readme.txt"),
        "Installation: put MyScript.dll and MyScript.ini in your scripts folder.\n",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    let files: usize = plan
        .operations
        .iter()
        .filter(|operation| operation.target_root == game.join("scripts"))
        .map(|operation| operation.file_count)
        .sum();
    let targets: Vec<_> = plan
        .operations
        .iter()
        .map(|operation| (&operation.source_root, &operation.target_root))
        .collect();
    let shipped = ["MyScript.dll", "MyScript.ini"];
    assert_eq!(files, shipped.len(), "both files go to scripts/: {targets:?}");
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_named_file_inside_a_mirrored_destination_is_not_nested_twice()
{
    // "Copy handling.dat to GTAIV/common/data" in a package whose wrapper
    // `Handling/` mirrors common/data: the file's words also spell the
    // wrapper, which became the source, so its whole tree was copied into
    // common/data and handling.dat landed in common/data/common/data,
    // where the game never reads it, with the readme beside it.
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-mirrored-destination-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
    let package = root.join("package");
    let wrapper = package.join("Handling");
    std::fs::create_dir_all(wrapper.join("common").join("data")).expect("create fixture");
    std::fs::write(wrapper.join("common").join("data").join("handling.dat"), b"h").expect("write fixture");
    std::fs::write(wrapper.join("readme.txt"), "Copy handling.dat to GTAIV/common/data and replace.\n")
        .expect("write fixture");
    let report = crate::prelude::analyze_package(&package, &game).expect("analyze fixture");
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: std::collections::BTreeSet::new(),
        excludes: std::collections::BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    let placements: Vec<_> = plan
        .operations
        .iter()
        .map(|operation| (&operation.source_root, &operation.target_root))
        .collect();
    let file = "Handling/common/data/handling.dat";
    let landed: Vec<std::path::PathBuf> = plan
        .operations
        .iter()
        .filter_map(|operation| {
            if operation.source_root.eq_ignore_ascii_case(file)
            {
                return Some(operation.target_root.join("handling.dat"));
            }
            let prefix = format!("{}/", operation.source_root.to_ascii_lowercase());
            let relative = file.to_ascii_lowercase().strip_prefix(&prefix)?.to_string();
            return Some(operation.target_root.join(relative));
        })
        .collect();
    let expected = game.join("common").join("data").join("handling.dat");
    assert_eq!(landed, vec![expected], "handling.dat lands in common/data once: {placements:?}");
    std::fs::remove_dir_all(&root).expect("remove fixture");
}
