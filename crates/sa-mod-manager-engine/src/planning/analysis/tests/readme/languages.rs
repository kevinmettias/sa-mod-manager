//! Tests for readmes in other languages: Russian, Portuguese and Spanish copy steps, offered steps and `ModLoader` refusals.

use super::*;

#[test]
fn the_steps_for_players_without_modloader_are_offered_in_every_readme_language()
{
    // Portuguese, Spanish and Russian install steps are read, but "without
    // ModLoader" was known only in English. A readme with both methods had
    // its second one applied over the first, as English readmes once did:
    // the folder went into modloader/<mod>/gta3.img, the archive route for
    // players who do not use ModLoader. The Russian heading keeps its
    // Cyrillic capital ("Без"), which ASCII-only lowercasing left alone.
    let root = test_root("without_modloader_languages");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let readmes = [
        (
            "ru.zip",
            "Установка с ModLoader:\n- скопируйте папку \"Better Roads\" в modloader\n\nБез ModLoader:\n- замените файлы в gta3.img\n",
        ),
        (
            "pt.zip",
            "Instalação com ModLoader:\n- coloque a pasta \"Better Roads\" na pasta modloader\n\nInstalação sem ModLoader:\n- substitua os arquivos no gta3.img\n",
        ),
        (
            "es.zip",
            "Instalación con ModLoader:\n- pon la carpeta \"Better Roads\" en modloader\n\nInstalación sin ModLoader:\n- reemplaza los archivos en gta3.img\n",
        ),
    ];
    for (name, readme) in readmes
    {
        let package = root.join(name);
        write_zip_package(
            &package,
            &[("Pack/readme.txt", readme), ("Pack/Better Roads/road.txd", "t"), ("Pack/Better Roads/road.dff", "d")],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let id = name.trim_end_matches(".zip");
        let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();

        assert_eq!(targets, vec![root.join("modloader").join(format!("100_{id}"))], "{name}");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_russian_readme_places_the_files_it_names()
{
    // Russian readmes are read in their own code page, but install verbs
    // were known only transliterated ("skopiruyte"). "Скопируйте папку
    // Машина в папку modloader" was not read: the whole wrapper was
    // installed, and with a script the readme went into CLEO beside it.
    let root = test_root("russian_readmes");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let cases = [
        (
            "car.zip",
            vec![
                ("Pack/Машина/car.dff", "d"),
                ("Pack/Машина/car.txd", "t"),
                ("Pack/Readme.txt", "Установка:\nСкопируйте папку \"Машина\" в папку modloader.\n"),
            ],
            "Pack/Машина",
        ),
        (
            "script.zip",
            vec![("Pack/Script.cs", "cs"), ("Pack/Readme.txt", "Переместите файл Script.cs в папку CLEO.\n")],
            "Pack/Script.cs",
        ),
    ];
    for (name, files, named) in cases
    {
        let package = root.join(name);
        write_zip_package(&package, &files);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();

        assert_eq!(sources, vec![named], "{name}");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_portuguese_or_spanish_readme_places_the_files_it_names()
{
    // Spanish and Portuguese are language packs the readme reader knows,
    // but only "copiar", "copie" and "instalar" counted as install verbs.
    // "Coloque o arquivo Script.cs na pasta CLEO" and "Pon la carpeta
    // Coche dentro de modloader" were not read at all: the whole wrapper
    // was installed, the readme copied into CLEO beside the script.
    let root = test_root("portuguese_spanish_readmes");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let cases = [
        (
            "script.zip",
            vec![
                ("Pack/Script.cs", "cs"),
                ("Pack/Leia-me.txt", "Coloque o arquivo Script.cs na pasta CLEO.\n"),
            ],
            "Pack/Script.cs",
        ),
        (
            "car.zip",
            vec![
                ("Pack/Coche/coche.dff", "d"),
                ("Pack/Coche/coche.txd", "t"),
                ("Pack/Leeme.txt", "Pon la carpeta \"Coche\" dentro de modloader.\n"),
            ],
            "Pack/Coche",
        ),
    ];
    for (name, files, named) in cases
    {
        let package = root.join(name);
        write_zip_package(&package, &files);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();

        assert_eq!(sources, vec![named], "{name}");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_step_a_readme_offers_is_offered_in_every_readme_language()
{
    // "If you want, copy the Night folder" and "(Optional) Copy the Night
    // folder" offer the folder instead of installing it. The phrases were
    // English only: once Portuguese, Spanish and Russian install steps
    // were read, "Se quiser, coloque a pasta Night ...", "Si quieres, pon
    // la carpeta Night ..." and "(Необязательно) скопируйте папку Night
    // ..." installed the extra beside the main folder.
    let root = test_root("offered_steps_languages");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let readmes = [
        ("pt.zip", "Coloque a pasta Main na pasta modloader.\nSe quiser, coloque a pasta Night na pasta modloader.\n"),
        ("es.zip", "Pon la carpeta Main en modloader.\nSi quieres, pon la carpeta Night en modloader.\n"),
        ("ru.zip", "Скопируйте папку Main в modloader.\nПо желанию скопируйте папку Night в modloader.\n"),
        ("pt_opt.zip", "Coloque a pasta Main na pasta modloader.\n(Opcional) Coloque a pasta Night na pasta modloader.\n"),
        ("ru_opt.zip", "Скопируйте папку Main в modloader.\n(Необязательно) скопируйте папку Night в modloader.\n"),
    ];
    for (name, readme) in readmes
    {
        let package = root.join(name);
        write_zip_package(
            &package,
            &[("Pack/readme.txt", readme), ("Pack/Main/road.dff", "m"), ("Pack/Night/lamp.dff", "n")],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();

        assert_eq!(sources, vec!["Pack/Main"], "{name}: the offered folder is not installed");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_that_rejects_modloader_is_heeded_in_every_readme_language()
{
    // "not compatible with ModLoader" and "do not use ModLoader" place a
    // package in the game tree instead of a ModLoader folder, but the
    // phrases were English only. "não é compatível com o ModLoader", "no
    // es compatible con ModLoader" and "не совместим с ModLoader" left the
    // package in modloader/, which its author said it does not work from.
    let root = test_root("modloader_veto_languages");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let readmes = [
        ("pt.zip", "Extraia os arquivos na pasta do GTA SA (não é compatível com o ModLoader).\n"),
        ("es.zip", "Extrae los archivos en la carpeta del GTA SA (no es compatible con ModLoader).\n"),
        ("ru.zip", "Распакуйте файлы в папку с игрой (не совместим с ModLoader).\n"),
    ];
    for (name, readme) in readmes
    {
        let package = root.join(name);
        write_zip_package(
            &package,
            &[
                ("Readme.txt", readme),
                ("FirstPerson.asi", "asi"),
                ("FirstPerson.ini", "ini"),
                ("data/fonts/fp_font.dat", "dat"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let strategies: Vec<&str> = report
            .install_candidates
            .iter()
            .map(|candidate| candidate.target_strategy.as_str())
            .collect();

        assert!(!strategies.is_empty(), "{name}: the payload is planned");
        assert!(
            strategies.iter().all(|strategy| !strategy.contains("modloader")),
            "{name}: the readme veto removes every loader root: {strategies:?}"
        );
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}
