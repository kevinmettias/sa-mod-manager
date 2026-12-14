use super::*;

#[test]
fn ensure_gta_install_rejects_directory_without_executable()
{
    let root = temporary_root("ensure_gta_missing");
    let err = ensure_gta_install(&root).unwrap_err().to_string();
    assert!(err.contains("does not look like a supported game install"));
    fs::remove_dir_all(&root)
        .expect("the test fixture is created before this assertion reads it");
}


#[test]
fn ensure_gta_install_accepts_either_executable_name()
{
    for exe in ensure_gta_install_accepts_either_executable_name_cases()
    {
        let root = temporary_root(&format!("ensure_gta_{exe}"));
        fs::write(root.join(exe), b"")
            .expect("the test fixture is created before this assertion reads it");
        assert!(ensure_gta_install(&root).is_ok());
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
}


/// Cases for `ensure_gta_install_accepts_either_executable_name`, declared apart from the logic that reads them.
fn ensure_gta_install_accepts_either_executable_name_cases() -> Vec<&'static str>
{
    return vec!["gta_sa.exe", "gta-sa.exe"];
}
#[test]
fn resolves_variant_executable_and_rejects_unknown_variant()
{
    let root = temporary_root("variant_exec");
    let game = root.join("GTAIV");
    fs::create_dir_all(game.join("update")).expect("create fixture");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
    fs::write(game.join("EFLC.exe"), b"exe").expect("write fixture");
    fs::write(game.join("PlayGTAIV.exe"), b"exe").expect("write fixture");
    let install = crate::game::discover_install_at(&root).expect("GTA IV is detected");
    assert!(install.variants.iter().any(|variant| variant.id == "eflc"));

    let default = game_executable_path_for_variant(&root, None)
        .expect("default variant resolves")
        .expect("default executable exists");
    assert_eq!(default.file_name().and_then(OsStr::to_str), Some("GTAIV.exe"));
    let eflc = game_executable_path_for_variant(&root, Some("eflc"))
        .expect("eflc resolves")
        .expect("eflc executable exists");
    assert_eq!(eflc.file_name().and_then(OsStr::to_str), Some("EFLC.exe"));
    let err = game_executable_path_for_variant(&root, Some("bogus"))
        .expect_err("unknown variant is refused")
        .to_string();
    assert!(err.contains("known:"));

    let launcher = game_executable_path_for_launch(&root, Some("eflc"), Some("PlayGTAIV.exe"))
        .expect("launcher resolves")
        .expect("launcher exists");
    assert_eq!(launcher.file_name().and_then(OsStr::to_str), Some("PlayGTAIV.exe"));
    let missing = game_executable_path_for_launch(&root, None, Some("Nope.exe"))
        .expect_err("missing launcher is refused")
        .to_string();
    assert!(missing.contains("was not found"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

fn temporary_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    if root.exists()
    {
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
    fs::create_dir_all(&root)
        .expect("the test fixture is created before this assertion reads it");
    return root;
}
