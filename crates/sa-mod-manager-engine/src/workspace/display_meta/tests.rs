use super::*;

/// Fixture values: the display record set under judgment is what these name.
const SAMPLE_RECORD_COUNT: usize = 1200;

#[test]
fn effective_display_prefers_manual_then_provider_then_config()
{
    let root = state_root_fixture("effective");
    let config = ModConfigJson {
        id: "1490184569_ragdollphysics".to_string(),
        name: Some("1490184569 ragdollphysics".to_string()),
        package: PathBuf::from("x.rar"),
        release_version: Some("1.0".to_string()),
        ..ModConfigJson::default()
    };
    let record = ModDisplayRecord {
        title: Some("Ragdoll Physics".to_string()),
        summary: Some("Makes bodies ragdoll.".to_string()),
        source_kind: "nexus".to_string(),
        ..Default::default()
    };
    let display = effective_display(&root, &config, Some(&record), None);
    assert_eq!(display.title, "Ragdoll Physics");
    assert_eq!(display.summary.as_deref(), Some("Makes bodies ragdoll."));
    assert_eq!(display.title_source, "nexus");

    let meta = ModMeta {
        display_name: Some("My Ragdoll".to_string()),
        ..Default::default()
    };
    let display = effective_display(&root, &config, Some(&record), Some(&meta));
    assert_eq!(display.title, "My Ragdoll");
    assert_eq!(display.title_source, "manual");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_list_row_keeps_the_long_text_out_of_its_display()
{
    let root = state_root_fixture("list-display");
    let config = ModConfigJson { id: "mod".to_string(), ..ModConfigJson::default() };
    let record = ModDisplayRecord {
        title: Some("A Mod".to_string()),
        description: Some("A long description that a row does not show.".to_string()),
        page_url: Some("https://example.invalid/mod".to_string()),
        ..Default::default()
    };
    let full = effective_display(&root, &config, Some(&record), None);
    let row = list_display(&root, &config, Some(&record), None);
    assert_eq!((row.title.as_str(), row.summary.as_deref()), (full.title.as_str(), full.summary.as_deref()));
    assert_eq!(row.thumbnail_path, full.thumbnail_path);
    assert!(row.description.is_none() && row.page_url.is_none(), "the row does not copy them");
    assert!(full.description.is_some() && full.page_url.is_some());
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_release_page_called_after_its_version_does_not_name_the_mod()
{
    let root = state_root_fixture("version-title");
    let config = ModConfigJson { id: "console.anims".to_string(), ..ModConfigJson::default() };
    let shown = |title: &str, version: &str| {
        let record = ModDisplayRecord { title: Some(title.to_string()), version: Some(version.to_string()), ..Default::default() };
        let display = effective_display(&root, &config, Some(&record), None);
        return (display.title, display.version.unwrap_or_default());
    };
    let own = effective_display(&root, &config, None, None).title;
    assert!(own.to_lowercase().contains("anims"), "{own}");
    assert_eq!(shown("2.1.2", "latest"), (own.clone(), "2.1.2".to_string()));
    assert_eq!(shown("v1.4", "1.4.0"), (own, "1.4.0".to_string()));
    assert_eq!(shown("GTAIV.EFLC.FusionFix v5.1.2", "v5.1.2").0, "GTAIV.EFLC.FusionFix v5.1.2", "a name with a version stays");
    assert_eq!(shown("1942", "1.0").0, "1942", "a bare number can be a name");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn local_record_uses_package_metadata_and_readme()
{
    let root = state_root_fixture("local");
    let source = root.join("source");
    fs::create_dir_all(&source).expect("create source");
    fs::write(
        source.join("readme.txt"),
        "Ragdoll Physics\n\nA physics overhaul for San Andreas that makes bodies react.\n",
    )
    .expect("write readme");
    let config = ModConfigJson {
        id: "1490184569_ragdollphysics".to_string(),
        package: source.clone(),
        source_root: Some(source),
        ..ModConfigJson::default()
    };
    let record = local_record(&root, &config, None);
    assert_eq!(record.title.as_deref(), Some("Ragdoll Physics"));
    assert!(record.description.as_deref().is_some_and(|text| text.contains("physics overhaul")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_russian_instruction_heading_is_not_the_description()
{
    let root = state_root_fixture("russian-instruction");
    let source = root.join("source");
    fs::create_dir_all(&source).expect("create source");
    fs::write(
        source.join("readme.txt"),
        "Пошаговая инструкция по установке мода в игру\n\nНовая машина для Сан Андреаса с хорошими текстурами и звуком.\n",
    )
    .expect("write readme");
    let config = ModConfigJson {
        id: "russian_car".to_string(),
        package: source.clone(),
        source_root: Some(source),
        ..ModConfigJson::default()
    };
    let record = local_record(&root, &config, None);
    assert!(
        record.description.as_deref().is_some_and(|text| text.starts_with("Новая машина")),
        "the description is the readme's step-by-step heading: {:?}",
        record.description
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn saving_one_mods_title_never_replaces_a_display_file_it_could_not_read()
{
    // An unreadable display file reads as no records so a damaged cache
    // never breaks loading. Importing one mod then wrote that one record
    // over every other mod's title and description.
    let root = state_root_fixture("unreadable");
    let state = root.join(".sa-mod-manager");
    fs::create_dir_all(&state).expect("create fixture");
    let path = display_meta_path(&state);
    let damaged = "{\"version\":1,\"mods\":{\"a\":{\"title\":\"Keep me\"},}}";
    fs::write(&path, damaged).expect("write fixture");

    let mut records = read_display_meta(&state);
    records.insert(
        "b".to_string(),
        ModDisplayRecord {
            title: Some("B".to_string()),
            ..Default::default()
        },
    );
    let saved = write_display_meta(&state, &records);

    assert!(saved.is_err(), "the save is refused, not written over the records");
    assert_eq!(fs::read_to_string(&path).expect("read display file"), damaged);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_large_librarys_display_file_still_loads()
{
    // One record per mod, each description up to 4000 characters: a
    // large library outgrows the 4 MiB control-file cap, and a file past
    // it read as no records at all.
    let root = state_root_fixture("large");
    let state = root.join(".sa-mod-manager");
    let description = "d".repeat(DESCRIPTION_CHARS);
    let records: BTreeMap<String, ModDisplayRecord> = (0..SAMPLE_RECORD_COUNT)
        .map(|index| {
            (
                format!("mod{index:04}"),
                ModDisplayRecord {
                    title: Some(format!("Mod {index}")),
                    description: Some(description.clone()),
                    ..Default::default()
                },
            )
        })
        .collect();
    write_display_meta(&state, &records).expect("write records");
    assert!(
        fs::metadata(display_meta_path(&state)).expect("display file").len() > MAX_CONTROL_FILE_BYTES,
        "the fixture is past the control-file cap"
    );

    assert_eq!(read_display_meta(&state).len(), SAMPLE_RECORD_COUNT);
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// What a mod with this id is called and what is said of it, by its readme alone.
fn told_by_readme(id: &str, readme: &str) -> (String, Option<String>)
{
    let root = state_root_fixture(id);
    let source = root.join("source");
    fs::create_dir_all(&source).expect("create source");
    fs::write(source.join("readme.txt"), readme).expect("write readme");
    let config = ModConfigJson { id: id.to_string(), package: source.clone(), source_root: Some(source), ..ModConfigJson::default() };
    let record = local_record(&root, &config, None);
    fs::remove_dir_all(&root).expect("remove fixture");
    return (record.title.expect("a title"), record.summary);
}

#[test]
fn how_to_install_a_mod_is_not_what_it_is()
{
    let readme = "------- Instructions:\n\nExtract the folder \"WheelDetach\" to your folder of mods.\n\n\
        By default, it is relatively difficult for the wheel comes out.\n\
        If you think it is detaching too easy, configure it.\n";
    assert_eq!(told_by_readme("wheel_detach", readme), ("Wheel Detach".to_string(), None));

    let readme = "Copy it into the game.\n\nRoads and lamps get a new look in every city of the state.\n\nInstallation\n\nNothing special is asked for here at all.\n";
    let (_, summary) = told_by_readme("roads", readme);
    assert_eq!(summary.as_deref(), Some("Roads and lamps get a new look in every city of the state."));

    let readme = "== Installation ==\n\nMany words on where the files belong go here.\n\n== Description ==\n\nTrees sway in the wind and lose their leaves.\n";
    let (_, summary) = told_by_readme("trees", readme);
    assert_eq!(summary.as_deref(), Some("Trees sway in the wind and lose their leaves."), "a later part tells it");
}

#[test]
fn a_sentence_or_a_line_of_credits_is_not_a_name()
{
    let name = |id: &str, line: &str| return told_by_readme(id, &format!("{line}\n")).0;
    assert_eq!(name("gravity_fix", "Jump fix: Somebody"), "Gravity Fix");
    assert_eq!(name("myths_maker", "Type \"MYTHS\" to open the setup menu."), "Myths Maker");
    assert_eq!(name("wind_farm", "The wind farm works at night"), "Wind Farm");
    assert_eq!(name("auto_recoil", "Mod: Auto Recoil for every weapon"), "Auto Recoil for every weapon");
}

#[test]
fn a_name_is_not_said_again_as_the_description()
{
    let (title, summary) = told_by_readme("green_bottles", "Ten Green Bottles in high resolution\n");
    assert_eq!((title.as_str(), summary), ("Ten Green Bottles in high resolution", None));
}

#[test]
fn a_labelled_line_or_thanks_say_nothing_of_the_mod()
{
    let (name, description) = told_by_readme(
        "ladders",
        "Climb the ladders of the city\n\nDefault keys for climbing up/down: L and I\n\nLadder model: Some Studio Of Games\n\nThanks to everybody who has tried it out for me.\n\nDescription: Every ladder of the city can be climbed now.\n",
    );
    assert_eq!(name, "Climb the ladders of the city");
    assert_eq!(description.as_deref(), Some("Every ladder of the city can be climbed now."));

    let (name, _) = told_by_readme("climbing", "\nInstall it first\n\nDefault keys for climbing up/down: L and I\n");
    assert_eq!(name, "Climbing", "a label is no name");
}

#[test]
fn a_description_does_not_begin_in_the_middle_of_a_sentence()
{
    let (_, description) = told_by_readme("sky", "Sky\n\nCopy the file into the game, and to be\nso nice to everyone it is in here two times now.\n");
    assert_eq!(description, None);
    let (_, description) = told_by_readme("sky", "Sky\n\nCredits: Somebody for the drops of water\n         Somebody else for being helpful all the time.\n");
    assert_eq!(description, None);
}

#[test]
fn names_found_by_older_rules_are_outdated_until_all_are_read_again()
{
    let root = state_root_fixture("rules");
    assert!(!are_names_outdated(&root), "there are none yet");
    let state = root.join(".sa-mod-manager");
    let source = root.join("source");
    fs::create_dir_all(state.join("mods/wheel")).expect("create mod");
    fs::create_dir_all(&source).expect("create source");
    fs::write(source.join("readme.txt"), "Instructions:\n\nBy default, the wheel comes off with difficulty.\n").expect("write readme");
    let config = serde_json::json!({ "id": "wheel", "package": source, "source_root": source });
    fs::write(state.join("mods/wheel/mod.json"), config.to_string()).expect("write config");
    let old = "{\"version\":1,\"mods\":{\"wheel\":{\"title\":\"By default, the wheel\",\"source_kind\":\"readme\"}}}";
    fs::write(display_meta_path(&state), old).expect("write names");
    assert!(are_names_outdated(&root));

    write_display_meta(&state, &read_display_meta(&state)).expect("write one");
    assert!(are_names_outdated(&root), "one new record does not renew the others");
    backfill_display_metadata(&root).expect("read them again");
    assert!(!are_names_outdated(&root));
    assert_eq!(read_display_meta(&state).get("wheel").and_then(|record| return record.title.clone()).as_deref(), Some("Wheel"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

fn state_root_fixture(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-display-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    if root.exists()
    {
        fs::remove_dir_all(&root).expect("remove old fixture");
    }
    fs::create_dir_all(&root).expect("create fixture");
    return root;
}
