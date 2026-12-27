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
