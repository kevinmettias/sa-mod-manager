
#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::prelude::{
        ProfileJson, ProfileModActivation, ProfileModEntry, ensure_state, load_profile_for_edit,
        unix_now, write_profile_json,
    };
    use std::env;
    use std::fs;

    fn export_entry(id: &str, activation: ProfileModActivation, load_order: i32) -> ProfileModEntry
    {
        return ProfileModEntry {
            id: id.to_string(),
            enabled: activation.is_enabled(),
            load_order,
            config: std::path::PathBuf::from(format!("{id}.json")),
            ..Default::default()
        };
    }

    #[test]
    fn mo2_import_can_apply_activation_markers()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-activation-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "act".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("high", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "-low
+high
").fixture("write list");
        let imported = import_profile_order(
            &root,
            "act",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: true,
                dry_run: false,
            },
        )
        .fixture("import list");
        assert_eq!(imported.deactivated, 1);
        assert_eq!(imported.activated, 0);
        assert_eq!(
            imported.matched,
            vec!["high".to_string(), "low".to_string()],
            "a disabled entry keeps its slot; MO2's top is highest priority"
        );
        let read = load_profile_for_edit(&root, "act").fixture("read profile");
        let low = read
            .mods
            .iter()
            .find(|entry| entry.id == "low")
            .fixture("low is present");
        assert!(!low.enabled, "the - marker disables the matched entry");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_dry_run_import_reports_without_writing_the_profile()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-dry-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "preview".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("high", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "-low
+high
")
        .fixture("write list");
        let imported = import_profile_order(
            &root,
            "preview",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: true,
                dry_run: true,
            },
        )
        .fixture("preview import");
        assert_eq!(imported.matched, vec!["high".to_string(), "low".to_string()]);
        assert_eq!(imported.deactivated, 1);
        let read = load_profile_for_edit(&root, "preview").fixture("read profile");
        let low = read
            .mods
            .iter()
            .find(|entry| entry.id == "low")
            .fixture("low is present");
        assert!(low.enabled, "a dry run does not apply the - marker");
        assert_eq!(low.load_order, 0, "a dry run does not reorder");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

}
