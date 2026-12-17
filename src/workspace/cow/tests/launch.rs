//! Tests of preparing and launching an environment: tampered, never-built, stale and earlier-revision environments.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn launch_refuses_a_tampered_environment()
{
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    fs::write(environment_root(&root, "p").join("data").join("mod.dat"), b"tampered")
        .fixture("tamper");
    let error = launch_environment(&root, "p", LaunchWait::Detach).expect_err("tampered launch");
    assert!(format!("{error}").contains("does not verify"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[cfg(windows)]
#[test]
fn launches_a_verified_environment()
{
    let root = fixture();
    let command = std::env::var_os("COMSPEC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32\cmd.exe"));
    fs::copy(&command, root.join("gta_sa.exe")).fixture("copy cmd.exe fixture");
    let profile_path = state_directory(&root).join("profiles").join("p.json");
    let mut profile = read_profile_json(&profile_path).fixture("read profile");
    profile.launch_executable = Some("gta_sa.exe".to_string());
    profile.launch_args = vec!["/c".to_string(), "exit 0".to_string()];
    write_profile_json(&root, &profile).fixture("rewrite profile");
    build_environment(&root, "p").fixture("build");
    let report = launch_environment(&root, "p", LaunchWait::Wait).fixture("launch");
    assert_eq!(report.exit_code, Some(0));
    assert!(report.pid > 0);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_launch_prepares_an_environment_never_built_or_gone_stale()
{
    // The UI's Play builds an environment never built and rebuilds a
    // stale one before launching. `launch-active` (Steam's "Last
    // profile") launched without either: a never-built environment was
    // refused as one that "does not verify: no file details", and a
    // profile changed since its build stayed unplayable from Steam.
    let root = fixture();
    let refused = launch_environment(&root, "p", LaunchWait::Detach)
        .expect_err("a never-built environment is not launched")
        .to_string();
    assert!(refused.contains("not built"), "{refused}");

    let prepared = prepare_environment_for_launch(&root, "p").fixture("prepare");
    assert!(prepared.is_some(), "a never-built environment is built");
    assert!(environment_status(&root, "p").fixture("status").built);
    assert!(prepare_environment_for_launch(&root, "p").fixture("prepare").is_none(), "a current one is launched as it is");

    let path = state_directory(&root).join("profiles").join("p.json");
    let mut profile = read_profile_json(&path).fixture("read profile");
    profile.mods.first_mut().fixture("a member").enabled = false;
    write_profile_json(&root, &profile).fixture("change the profile");
    assert!(environment_status(&root, "p").fixture("status").stale);
    assert!(prepare_environment_for_launch(&root, "p").fixture("prepare").is_some(), "a stale one is rebuilt");
    assert!(!environment_status(&root, "p").fixture("status").stale);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_environment_recorded_in_the_earlier_revision_form_is_re_recorded_not_rebuilt_before_a_launch()
{
    // An environment built before launch settings were left out of the
    // revision recorded the whole profile file. That revision still
    // counts, but the save vault a launch binds would make it stale part
    // way through the launch, so preparing the launch records the current
    // form first. It used to rebuild instead: a whole copy of the game,
    // minutes long with nothing on screen, stopped part way from Steam.
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let mut manifest = read_manifest(&root, "p").fixture("read manifest").fixture("manifest");
    let earlier = super::super::super::inputs_revision::earlier_profile_inputs_revision(&root, "p");
    manifest.inputs_revision = Some(earlier.fixture("earlier revision"));
    write_manifest_file(&root, "p", &manifest).fixture("record the earlier revision");
    assert!(!environment_status(&root, "p").fixture("status").stale, "an earlier revision still counts");

    let built_at = read_manifest(&root, "p").fixture("read manifest").fixture("manifest").created_unix;

    let prepared = prepare_environment_for_launch(&root, "p").fixture("prepare");
    assert!(prepared.is_none(), "launched as it is, not rebuilt");
    let manifest = read_manifest(&root, "p").fixture("read manifest").fixture("manifest");
    assert_eq!(
        manifest.inputs_revision,
        super::super::super::profile_inputs_revision(&root, "p").ok(),
        "the current form is recorded"
    );
    assert_eq!(manifest.created_unix, built_at, "the same environment");
    assert!(!environment_status(&root, "p").fixture("status").stale);
    assert!(verify_environment_fast(&root, "p").fixture("verify").ok, "and it still verifies");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
