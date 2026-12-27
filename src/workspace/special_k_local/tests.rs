use super::*;
use crate::prelude::FixtureValue;
use std::env;

/// The names `packages/gta-sa/special-k.toml` gives.
const LOCAL_PROXY: &str = "d3d9.dll";
const LOCAL_CONFIG: &str = "d3d9.ini";
const SPECIAL_K_32: &str = "SpecialK32.dll";

#[test]
fn a_local_wrapper_is_installed_recorded_and_removed()
{
    let root = fixture_root("install");
    let profile = "save-july-2026";
    write_environment_fixture(&root, profile);
    let special_k = root.join("SpecialK");
    fs::create_dir_all(&special_k).fixture("create Special K");
    fs::write(special_k.join(SPECIAL_K_32), b"fake-special-k-32")
        .fixture("write Special K payload");

    let status = install_special_k_local(&root, profile, Some(&special_k))
        .fixture("install local wrapper");
    assert!(status.enabled);
    assert!(status.installed);
    assert_eq!(status.proxy.as_deref(), Some(LOCAL_PROXY));
    assert_eq!(status.config.as_deref(), Some(LOCAL_CONFIG));

    let environment = super::super::cow::environment_root(&root, profile);
    assert_eq!(
        fs::read(environment.join(LOCAL_PROXY)).fixture("read proxy"),
        b"fake-special-k-32"
    );
    let config = fs::read(environment.join(LOCAL_CONFIG)).fixture("read config");
    let (bom, body) = config
        .split_at_checked(UTF16_CODE_UNIT_BYTES)
        .fixture("the config opens with a byte-order mark");
    assert_eq!(
        bom,
        &UTF16_LE_BOM
    );
    let config_text = String::from_utf16_lossy(
        &body
            .as_chunks::<UTF16_CODE_UNIT_BYTES>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect::<Vec<u16>>(),
    );
    assert!(config_text.contains("d3d9=true"), "{config_text}");
    assert!(config_text.contains("d3d11=false"), "{config_text}");
    assert!(config_text.contains("AutoInjectSteamAPI=false"), "{config_text}");
    assert!(config_text.starts_with("[Compatibility.General]\r\nAsyncInit=false\r\n"), "{config_text}");

    let manifest = super::super::cow::environment_overlay_entry(
        &root,
        profile,
        LOCAL_PROXY,
    )
    .fixture("proxy manifest entry");
    assert_eq!(manifest.mod_id.as_deref(), Some(LOCAL_OWNER));
    // The config is SK-owned after launch, so it is not a manifest entry;
    // the proxy is the manager-owned, verified file.
    assert!(
        super::super::cow::environment_overlay_entry(&root, profile, LOCAL_CONFIG).is_none()
    );
    assert!(!environment.join("SpecialK.ini").exists());

    let status = remove_special_k_local(&root, profile).fixture("remove local wrapper");
    assert!(!status.enabled);
    assert!(!status.installed);
    assert!(!environment.join(LOCAL_PROXY).exists());
    assert!(!environment.join(LOCAL_CONFIG).exists());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_enabled_wrapper_is_restored_for_a_rebuilt_environment()
{
    let root = fixture_root("rebuild");
    let profile = "save-july-2026";
    write_environment_fixture(&root, profile);
    let special_k = root.join("SpecialK");
    fs::create_dir_all(&special_k).fixture("create Special K");
    fs::write(special_k.join(SPECIAL_K_32), b"fake-special-k-32")
        .fixture("write Special K payload");
    install_special_k_local(&root, profile, Some(&special_k))
        .fixture("install local wrapper");

    // A rebuild produces a fresh environment and manifest with no overlays.
    let environment = super::super::cow::environment_root(&root, profile);
    fs::remove_dir_all(&environment).fixture("remove environment");
    write_environment_fixture(&root, profile);
    ensure_for_launch(&root, profile).fixture("restore wrapper");
    // The folder given at install, not whichever Special K this PC has.
    assert_eq!(
        fs::read(environment.join(LOCAL_PROXY)).fixture("read the restored proxy"),
        b"fake-special-k-32"
    );
    assert!(environment.join(LOCAL_CONFIG).is_file());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Every launch of an environment comes through here, so a game whose package
/// knows nothing of Special K must not be stopped by it.
#[test]
fn a_game_without_a_declared_wrapper_launches_and_is_told_when_it_asks_for_one()
{
    let root = fixture_root("undeclared");
    fs::remove_file(root.join("gta_sa.exe")).fixture("make it an unknown game");
    let profile = "plain";
    write_environment_fixture(&root, profile);

    ensure_for_launch(&root, profile).fixture("nothing to restore");

    let refusal = install_special_k_local(&root, profile, None).expect_err("no package declares a wrapper");
    assert!(refusal.to_string().contains("no loaded package says how Special K is installed"), "{refusal}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

fn fixture_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-special-k-local-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture root");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write the game");
    return root;
}

fn write_environment_fixture(root: &Path, profile: &str)
{
    let state = state_directory(root);
    fs::create_dir_all(state.join("profiles")).fixture("create profiles");
    fs::create_dir_all(state.join("deployments").join(profile).join("root"))
        .fixture("create environment root");
    let profile_document = serde_json::json!({
        "version": 1,
        "name": profile,
        "game_root": root.display().to_string(),
        "deployment": "environment",
        "mods": [],
    });
    fs::write(
        state.join("profiles").join(format!("{profile}.json")),
        serde_json::to_string_pretty(&profile_document).fixture("serialize profile"),
    )
    .fixture("write profile");
    let manifest = serde_json::json!({
        "version": 1,
        "profile": profile,
        "install_root": root.display().to_string(),
        "environment_root": state
            .join("deployments")
            .join(profile)
            .join("root")
            .display()
            .to_string(),
        "created_unix": unix_now(),
        "write_isolated": true,
        "base": [],
        "overlay": [],
        "stats": {},
    });
    fs::write(
        state.join("deployments").join(profile).join("environment.json"),
        serde_json::to_string_pretty(&manifest).fixture("serialize manifest"),
    )
    .fixture("write manifest");
}
