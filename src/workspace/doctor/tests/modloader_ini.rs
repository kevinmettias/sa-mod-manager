//! Tests for findings about the profile active in modloader.ini.

use super::*;

#[test]
fn doctor_reports_another_managed_modloader_profile_left_active()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-managed-profile-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(&state).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    fs::create_dir_all(root.join("modloader")).expect("create fixture");
    fs::write(state.join("active-profile"), b"stress-test").expect("write fixture");
    fs::write(
        root.join("modloader").join("modloader.ini"),
        "[Folder.Config]\nProfile = SAMM_save-july-2026\n",
    )
    .expect("write fixture");

    let mut findings = Vec::new();
    super::super::collect_modloader_ini_findings(&root, &root, &mut findings);
    let finding = findings
        .iter()
        .find(|finding| finding.id == "activation.managed_profile_inactive")
        .expect("another managed profile left active is reported");
    assert!(
        finding.detail.contains("SAMM_save-july-2026")
            && finding.detail.contains("SAMM_stress-test")
            && finding.detail.contains("not been materialized"),
        "{finding:?}"
    );
    remove_fixture(&root);
}
