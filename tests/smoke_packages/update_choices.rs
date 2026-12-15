//! Updates and rollbacks that rename or drop content keep, or report, the profile's root and option choices.

use std::fs;
use super::*;

#[test]
fn an_update_that_renames_its_wrapper_folder_keeps_the_profiles_root_choices()
{
    // A package's roots are named by their path in it, and an update that
    // renames its wrapper folder (`Wrapped v1/` to `Wrapped v2/`) renames
    // every root. A profile that had switched `Wrapped v1/scripts` off then
    // held a setting for a root the mod no longer had, and the update
    // switched that content back on.
    let root = temp_root("renamed_wrapper");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    for version in ["1", "2"]
    {
        let folder = root.join(format!("v{version}"));
        fs::create_dir_all(&folder).expect("create version folder");
        let cleo = format!("Wrapped v{version}/CLEO/a.cs");
        let scripts = format!("Wrapped v{version}/scripts/b.asi");
        write_zip(&folder.join("Wrapped.zip"), &[(cleo.as_str(), b"cleo"), (scripts.as_str(), b"asi")]);
    }
    let package = |version: &str| root.join(format!("v{version}")).join("Wrapped.zip").display().to_string();
    run(&root, &["import", &package("1"), "--game", &game]);
    run(&root, &["profile-add", "default", "wrapped", "--game", &game]);
    run(&root, &["profile-root", "default", "wrapped", "Wrapped v1/scripts", "off", "--game", &game]);

    run(&root, &["import", &package("2"), "--game", &game]);

    let plan = run(&root, &["plan-run", "default", "--game", &game]);
    let plan = String::from_utf8_lossy(&plan.stdout);
    assert!(plan.contains("Wrapped v2/CLEO"), "{plan}");
    assert!(!plan.contains("Wrapped v2/scripts"), "the switched-off root stays off: {plan}");
    let preflight = run(&root, &["preflight", "default", "--game", &game]);
    let preflight = String::from_utf8_lossy(&preflight.stdout);
    assert!(!preflight.contains("matches no root"), "no setting is left behind: {preflight}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn rolling_an_update_back_keeps_the_profiles_root_choices()
{
    // A rollback restores the captured version's roots, named by the old
    // wrapper folder (`Wrapped v1/`). Each profile's switch had moved to
    // the update's names (`Wrapped v2/scripts`), and the rollback left it
    // there: the switched-off root came back on, as an update once did.
    let root = temp_root("rollback_renamed_wrapper");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    for version in ["1", "2"]
    {
        let folder = root.join(format!("v{version}"));
        fs::create_dir_all(&folder).expect("create version folder");
        let cleo = format!("Wrapped v{version}/CLEO/a.cs");
        let scripts = format!("Wrapped v{version}/scripts/b.asi");
        write_zip(&folder.join("Wrapped.zip"), &[(cleo.as_str(), b"cleo"), (scripts.as_str(), b"asi")]);
    }
    let package = |version: &str| root.join(format!("v{version}")).join("Wrapped.zip").display().to_string();
    run(&root, &["import", &package("1"), "--game", &game]);
    run(&root, &["profile-add", "default", "wrapped", "--game", &game]);
    run(&root, &["profile-root", "default", "wrapped", "Wrapped v1/scripts", "off", "--game", &game]);
    run(&root, &["import", &package("2"), "--game", &game]);

    run(&root, &["mod", "rollback", "wrapped", "--yes", "--game", &game]);

    let plan = run(&root, &["plan-run", "default", "--game", &game]);
    let plan = String::from_utf8_lossy(&plan.stdout);
    assert!(plan.contains("Wrapped v1/CLEO"), "the captured version is back: {plan}");
    assert!(!plan.contains("Wrapped v1/scripts"), "the switched-off root stays off: {plan}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_update_that_renames_its_wrapper_folder_keeps_the_chosen_option()
{
    // The option a mod was imported with is stored by its path in the
    // package (`Opt v1/Option B - Blue`). An update that renamed the
    // wrapper folder (`Opt v2/`) re-imported with the stored v1 path, which
    // named nothing: the mod kept no install root and installed nothing.
    let root = temp_root("renamed_wrapper_option");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    for version in ["1", "2"]
    {
        let folder = root.join(format!("v{version}"));
        fs::create_dir_all(&folder).expect("create version folder");
        let red = format!("Opt v{version}/Option A - Red/CLEO/car.cs");
        let blue = format!("Opt v{version}/Option B - Blue/CLEO/car.cs");
        write_zip(&folder.join("Opt.zip"), &[(red.as_str(), b"red"), (blue.as_str(), b"blue")]);
    }
    let package = |version: &str| root.join(format!("v{version}")).join("Opt.zip").display().to_string();
    run(&root, &["import", &package("1"), "--include", "Opt v1/Option B - Blue", "--game", &game]);

    run(&root, &["import", &package("2"), "--game", &game]);

    let config = fs::read_to_string(root.join(".sa-mod-manager").join("mods").join("opt").join("mod.json"))
        .expect("read mod config");
    let config: serde_json::Value = serde_json::from_str(&config).expect("parse mod config");
    let sources: Vec<&str> = config
        .pointer("/install_roots")
        .and_then(serde_json::Value::as_array)
        .expect("roots")
        .iter()
        .filter_map(|root| root["source"].as_str())
        .collect();
    assert_eq!(sources, vec!["Opt v2/Option B - Blue/CLEO"], "the chosen option installs: {config}");
    assert_eq!(config.pointer("/included_options"), Some(&serde_json::json!(["Opt v2/Option B - Blue"])), "{config}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_update_that_drops_the_chosen_option_says_so()
{
    // A mod imported with an option, updated to a version that no longer
    // has it, re-imported with the stored choice, which named nothing. The
    // plan knew (`--include ... names nothing`), but the import printed only
    // "imported", and the mod went on with no install root at all.
    let root = temp_root("dropped_option");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let first = root.join("v1");
    let second = root.join("v2");
    fs::create_dir_all(&first).expect("create v1");
    fs::create_dir_all(&second).expect("create v2");
    write_zip(
        &first.join("Opt.zip"),
        &[("Opt/Option A/CLEO/car.cs", b"a"), ("Opt/Option B/CLEO/car.cs", b"b")],
    );
    write_zip(
        &second.join("Opt.zip"),
        &[("Opt/Option A/CLEO/car.cs", b"a"), ("Opt/Option C/CLEO/car.cs", b"c")],
    );
    run(&root, &["import", &first.join("Opt.zip").display().to_string(), "--include", "Opt/Option B", "--game", &game]);

    let output = run(&root, &["import", &second.join("Opt.zip").display().to_string(), "--game", &game]);

    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(text.contains("Opt/Option B") && text.contains("names nothing"), "{text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
